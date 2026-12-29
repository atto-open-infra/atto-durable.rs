//! Local Linux reference supervisor. A separate stable lock inode protects rename.
pub mod machine;
use machine::*;
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};
type M = Machine<'static, u8, 2, 1>;
static C: Chart<u8> = Chart {
    nodes: &[
        Node(1, None, 0),
        Node(2, Some(1), 0),
        Node(3, Some(1), 0),
        Node(5, None, 1),
    ],
    edges: &[Edge(2, 1, 3, 0), Edge(3, 2, 2, 0)],
};

fn install(dir: &Path, expected: Option<&[u8]>, candidate: &[u8; 46]) -> io::Result<bool> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("fence"))?;
    lock.lock()?;
    let path = dir.join("current");
    match fs::read(&path) {
        Ok(bytes) if Some(bytes.as_slice()) != expected => return Ok(false),
        Ok(_) => (),
        Err(e) if e.kind() == io::ErrorKind::NotFound && expected.is_none() => (),
        Err(e) => return Err(e),
    }
    let temp = dir.join("pending");
    let mut f = File::create(&temp)?;
    f.write_all(candidate)?;
    f.sync_all()?;
    fs::rename(temp, path)?;
    File::open(dir)?.sync_all()?;
    Ok(true)
}
fn invalid(e: Failure) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{e:?}"))
}
fn restart(dir: &Path, observed: &[u8], identity: (u64, u64, u64)) -> io::Result<Option<M>> {
    let m = M::restore(&C, observed, identity).map_err(invalid)?;
    Ok(install(dir, Some(observed), &m.checkpoint().map_err(invalid)?)?.then_some(m))
}
// A failed commit consumes the tentative instance. Only publish after success.
fn deliver(dir: &Path, mut m: M, event: u8) -> io::Result<Option<M>> {
    let before = m.checkpoint().map_err(invalid)?;
    let s = m.snapshot();
    m.send(s.epoch, event).map_err(invalid)?;
    m.turn::<4>(s.epoch, s.version).map_err(invalid)?;
    Ok(install(dir, Some(&before), &m.checkpoint().map_err(invalid)?)?.then_some(m))
}
#[test]
fn restart_race() {
    let dir = std::env::temp_dir().join(format!(
        "hsm-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let old = M::new(
        &C,
        Image {
            actor: 7,
            epoch: 1,
            version: 0,
            active: [2, 5],
            deadline: None,
            now: 0,
        },
    )
    .unwrap();
    let b = old.checkpoint().unwrap();
    assert!(install(&dir, None, &b).unwrap());
    fs::write(dir.join("pending"), b"torn").unwrap();
    let mut winners = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| restart(&dir, &b, (7, 1, 0)).unwrap()))
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(winners.len(), 1);
    assert!(deliver(&dir, old, 1).unwrap().is_none());
    let live = deliver(&dir, winners.pop().unwrap(), 1).unwrap().unwrap();
    assert_eq!(live.snapshot().active, [3, 5]);
    let disk = fs::read(dir.join("current")).unwrap();
    assert_eq!(disk, live.checkpoint().unwrap());
    assert!(restart(&dir, &disk, (7, 2, 0)).is_err());
    let fresh = restart(&dir, &disk, (7, 2, 1)).unwrap().unwrap();
    assert_eq!(fresh.snapshot().epoch, 3);
    assert_eq!(fresh.snapshot().active, [3, 5]);
    fs::remove_dir_all(dir).unwrap();
}
pub mod replay;
#[test]
fn virtual_time_delivery() {
    let mut m = M::new(
        &C,
        Image {
            actor: 7,
            epoch: 1,
            version: 0,
            active: [2, 5],
            deadline: Some(20),
            now: 0,
        },
    )
    .unwrap();
    let mut clock = replay::Clock::default();
    clock.schedule(20, 7, 2, 2).unwrap();
    clock.schedule(10, 7, 1, 1).unwrap();
    while let Some((time, id, e)) = clock.pop() {
        let s = m.snapshot();
        assert_eq!(s.actor, id);
        if time == 20 {
            m.advance(time, e).unwrap()
        } else {
            m.advance(time, 2).unwrap();
            m.send(s.epoch, e).unwrap()
        }
        m.turn::<4>(s.epoch, s.version).unwrap();
    }
    assert_eq!(m.snapshot().active, [2, 5]);
    assert_eq!(m.snapshot().version, 2);
}
