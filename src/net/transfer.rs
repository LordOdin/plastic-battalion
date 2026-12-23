//! Negotiate a validated map before the lobby becomes ready. Names are display
//! labels only. The guest never opens a host-supplied path or writes a download.
use super::*;
use crate::map;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::{Arc, atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}};

#[derive(Clone)]
pub struct SharedMap {
    pub name: String,
    pub bytes: Arc<Vec<u8>>,
    digest: [u8; 32],
    pub downloaded: bool,
    pub survival: bool,
}

impl SharedMap {
    pub fn open(path: &Path) -> Result<Self, String> {
        let bytes = map::load(path)?;
        let survival = map::parse(&bytes)?.0.setup.is_some_and(|s| s.survival.is_some());
        let name = path.file_stem().unwrap_or_default().to_string_lossy().chars().take(32).collect();
        Ok(Self { name, survival, digest: Sha256::digest(&bytes).into(), bytes: Arc::new(bytes), downloaded: false })
    }
}

#[derive(Default)]
pub struct Progress {
    cancelled: AtomicBool,
    percent: AtomicUsize,
}

pub struct Handshake {
    pub answer: Receiver<Result<(Link, Match), String>>,
    progress: Arc<Progress>,
}

impl Handshake {
    pub(super) fn run(f: impl FnOnce(&Progress) -> Result<(Link, Match), String> + Send + 'static) -> Self {
        let (tell, answer) = channel();
        let progress = Arc::new(Progress::default());
        let worker = progress.clone();
        std::thread::spawn(move || { let _ = tell.send(f(&worker)); });
        Self { answer, progress }
    }

    pub fn percent(&self) -> usize { self.progress.percent.load(Relaxed) }
}

impl Drop for Handshake {
    fn drop(&mut self) { self.progress.cancelled.store(true, Relaxed); }
}

impl Progress {
    fn check(&self, done: usize, total: usize) -> Result<(), String> {
        if self.cancelled.load(Relaxed) { return Err("Transfer cancelled".into()); }
        self.percent.store((done as u64 * 100 / total as u64) as usize, Relaxed);
        Ok(())
    }
}

const CHUNK: usize = 128 * 1024;
fn lost(_: std::io::Error) -> String { "Map transfer interrupted".into() }

pub(super) fn offer(stream: &mut TcpStream, map: Option<&SharedMap>, progress: &Progress) -> Result<(), String> {
    let len = map.map_or(0, |m| m.bytes.len() as u32);
    stream.write_all(&len.to_le_bytes()).map_err(lost)?;
    let mut reply = [0];
    if let Some(map) = map {
        stream.write_all(&[map.name.len() as u8]).map_err(lost)?;
        stream.write_all(map.name.as_bytes()).map_err(lost)?;
        stream.write_all(&map.digest).map_err(lost)?;
        stream.read_exact(&mut reply).map_err(lost)?;
        match reply[0] {
            0 => {}
            1 => {
                for (n, chunk) in map.bytes.chunks(CHUNK).enumerate() {
                    progress.check(n * CHUNK, map.bytes.len())?;
                    stream.write_all(chunk).map_err(lost)?;
                }
                progress.check(map.bytes.len(), map.bytes.len())?;
            }
            _ => return Err("Invalid map request".into()),
        }
    }
    stream.read_exact(&mut reply).map_err(lost)?;
    if reply != [1] { return Err("Guest could not load the map".into()); }
    Ok(())
}

pub(super) fn accept(stream: &mut TcpStream, progress: &Progress) -> Result<Option<SharedMap>, String> {
    let mut word = [0; 4];
    stream.read_exact(&mut word).map_err(lost)?;
    let len = u32::from_le_bytes(word) as usize;
    if len == 0 {
        stream.write_all(&[1]).map_err(lost)?;
        return Ok(None);
    }
    if len > map::LIMIT { return Err("Host map exceeds 256 MiB".into()); }
    let mut count = [0];
    stream.read_exact(&mut count).map_err(lost)?;
    if !(1..=128).contains(&count[0]) { return Err("Invalid map name".into()); }
    let mut name = vec![0; count[0] as usize];
    stream.read_exact(&mut name).map_err(lost)?;
    let name = String::from_utf8(name).map_err(|_| "Invalid map name")?;
    if name.chars().any(char::is_control) { return Err("Invalid map name".into()); }
    let mut digest = [0; 32];
    stream.read_exact(&mut digest).map_err(lost)?;
    let local = map::discover().into_iter()
        .filter(|p| p.file_stem().is_some_and(|s| s.to_string_lossy() == name)
            && p.metadata().is_ok_and(|m| m.len() == len as u64))
        .find_map(|p| map::load(p).ok().filter(|bytes| Sha256::digest(bytes)[..] == digest));
    let downloaded = local.is_none();
    stream.write_all(&[downloaded as u8]).map_err(lost)?;
    let bytes = if let Some(bytes) = local {
        bytes
    } else {
        let mut bytes = Vec::new();
        while bytes.len() < len {
            let start = bytes.len();
            progress.check(start, len)?;
            bytes.resize((start + CHUNK).min(len), 0);
            stream.read_exact(&mut bytes[start..]).map_err(lost)?;
        }
        progress.check(len, len)?;
        if Sha256::digest(&bytes)[..] != digest { return Err("Map transfer did not match the host".into()); }
        bytes
    };
    let survival = map::parse(&bytes)?.0.setup.is_some_and(|s| s.survival.is_some());
    stream.write_all(&[1]).map_err(lost)?;
    Ok(Some(SharedMap { name, survival, bytes: Arc::new(bytes), digest, downloaded }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exchange(map: SharedMap) -> Result<SharedMap, String> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let mut host = listener.accept().unwrap().0;
        let worker = std::thread::spawn(move || offer(&mut host, Some(&map), &Progress::default()));
        let received = accept(&mut client, &Progress::default());
        drop(client);
        assert_eq!(worker.join().unwrap().is_ok(), received.is_ok());
        received.map(Option::unwrap)
    }

    #[test]
    fn missing_map_is_transferred_and_validated_before_acknowledgement() {
        let mesh = crate::scene::MESHES[1];
        let mut data = b"PBM1".to_vec();
        for n in [1, 0, mesh.len() as u32] { data.extend(n.to_le_bytes()); }
        data.extend(mesh);
        let mut map = SharedMap {
            name: "Transfer fixture".into(), survival: false, digest: Sha256::digest(&data).into(),
            bytes: Arc::new(data), downloaded: false,
        };
        let guest = exchange(map.clone()).unwrap();
        assert!(guest.downloaded);
        assert_eq!(guest.bytes, map.bytes);
        map.digest[0] ^= 1;
        assert!(exchange(map.clone()).is_err());
        map.bytes = Arc::new(b"invalid map".to_vec());
        map.digest = Sha256::digest(&*map.bytes).into();
        assert!(exchange(map).is_err());
    }

    #[test]
    fn matching_yard_uses_local_copy_and_a_different_file_is_transferred() {
        let Some(path) = map::discover().into_iter().find(|p| p.ends_with("Hosepipe Hollow.pbmap")) else { return };
        let mut map = SharedMap::open(&path).unwrap();
        let guest = exchange(map.clone()).unwrap();
        assert!(!guest.downloaded);
        assert_eq!(guest.bytes, map.bytes);
        drop(guest);
        // Change the first vertex colour without changing the file size or name.
        let data = Arc::make_mut(&mut map.bytes);
        let blocks = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
        data[12 + blocks * 24 + 4 + 32 + 12] ^= 1;
        map.digest = Sha256::digest(&*data).into();
        let guest = exchange(map.clone()).unwrap();
        assert!(guest.downloaded);
        assert_eq!(guest.bytes, map.bytes);
    }
}
