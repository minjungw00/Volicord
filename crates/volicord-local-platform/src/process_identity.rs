//! Linux identity of the running executable, independent of its path on disk.

use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::PathBuf,
};

pub struct LinuxProcessIdentity {
    pub pid: u32,
    pub start_ticks: u64,
    pub boot_id: String,
    pub executable_path: PathBuf,
    pub executable_sha256: String,
}

impl LinuxProcessIdentity {
    pub fn current() -> io::Result<Self> {
        let stat = fs::read_to_string("/proc/self/stat")?;
        let start_ticks = stat
            .rsplit_once(") ")
            .and_then(|(_, fields)| fields.split_whitespace().nth(19))
            .ok_or_else(|| io::Error::other("missing process start identity"))?
            .parse()
            .map_err(io::Error::other)?;
        let boot_id = fs::read_to_string("/proc/sys/kernel/random/boot_id")?
            .trim()
            .to_owned();
        let executable_path = fs::read_link("/proc/self/exe")?;
        let mut file = fs::File::open("/proc/self/exe")?;
        let mut hash = Sha256::new();
        let mut chunk = [0; 64 * 1024];
        loop {
            let count = file.read(&mut chunk)?;
            if count == 0 {
                break;
            }
            hash.update(&chunk[..count]);
        }
        Ok(Self {
            pid: std::process::id(),
            start_ticks,
            boot_id,
            executable_path,
            executable_sha256: format!("{:x}", hash.finalize()),
        })
    }
}
