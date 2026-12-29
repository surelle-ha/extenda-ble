//! Read-only controller capability probe. Run under Linux with CAP_NET_RAW.
#[cfg(not(target_os = "linux"))]
compile_error!("This qualification tool requires Linux Bluetooth HCI sockets");
use std::{
    env, io, mem,
    os::raw::{c_int, c_void},
    time::{Duration, Instant},
};

#[repr(C)]
struct SockAddrHci {
    family: u16,
    device: u16,
    channel: u16,
}
#[repr(C)]
struct HciFilter {
    type_mask: u32,
    event_mask: [u32; 2],
    opcode: u16,
}
#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}
extern "C" {
    fn socket(domain: c_int, kind: c_int, protocol: c_int) -> c_int;
    fn bind(fd: c_int, address: *const c_void, length: u32) -> c_int;
    fn setsockopt(fd: c_int, level: c_int, name: c_int, value: *const c_void, length: u32)
        -> c_int;
    fn read(fd: c_int, buffer: *mut c_void, count: usize) -> isize;
    fn write(fd: c_int, buffer: *const c_void, count: usize) -> isize;
    fn poll(fds: *mut PollFd, count: usize, timeout: c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
}
struct Hci(c_int);
impl Drop for Hci {
    fn drop(&mut self) {
        unsafe {
            close(self.0);
        }
    }
}
impl Hci {
    fn open(device: u16) -> io::Result<Self> {
        let fd = unsafe { socket(31, 3 | 0x80000, 1) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let hci = Self(fd);
        let address = SockAddrHci {
            family: 31,
            device,
            channel: 0,
        };
        if unsafe {
            bind(
                fd,
                &address as *const _ as *const c_void,
                mem::size_of_val(&address) as u32,
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        let filter = HciFilter {
            type_mask: 1 << 4,
            event_mask: [(1 << 14) | (1 << 15), 0],
            opcode: 0,
        };
        if unsafe {
            setsockopt(
                fd,
                0,
                2,
                &filter as *const _ as *const c_void,
                mem::size_of_val(&filter) as u32,
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(hci)
    }
    fn command(&self, opcode: u16) -> io::Result<Vec<u8>> {
        let packet = [1, opcode as u8, (opcode >> 8) as u8, 0];
        if unsafe { write(self.0, packet.as_ptr() as *const c_void, packet.len()) }
            != packet.len() as isize
        {
            return Err(io::Error::last_os_error());
        }
        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline {
            let mut p = PollFd {
                fd: self.0,
                events: 1,
                revents: 0,
            };
            if unsafe { poll(&mut p, 1, 1000) } < 0 {
                return Err(io::Error::last_os_error());
            }
            if p.revents & 1 == 0 {
                continue;
            }
            let mut buf = [0u8; 260];
            let n = unsafe { read(self.0, buf.as_mut_ptr() as *mut c_void, buf.len()) };
            if n < 0 {
                return Err(io::Error::last_os_error());
            }
            let n = n as usize;
            if n >= 7
                && buf[0] == 4
                && buf[1] == 14
                && u16::from_le_bytes([buf[4], buf[5]]) == opcode
            {
                return Ok(buf[6..n].to_vec());
            }
            if n >= 7
                && buf[0] == 4
                && buf[1] == 15
                && u16::from_le_bytes([buf[5], buf[6]]) == opcode
                && buf[3] != 0
            {
                return Ok(vec![buf[3]]);
            }
        }
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "controller command timed out",
        ))
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let device = env::args().nth(1).unwrap_or_else(|| "0".into()).parse()?;
    let hci = Hci::open(device)?;
    for (name, opcode) in [
        ("local_version", 0x1001),
        ("supported_commands", 0x1002),
        ("le_features", 0x2003),
        ("max_adv_data_length", 0x203a),
        ("supported_advertising_sets", 0x203b),
    ] {
        let result = hci.command(opcode)?;
        let bytes = result
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        println!("{{\"command\":\"{name}\",\"opcode\":{opcode},\"return_hex\":\"{bytes}\"}}");
        if name == "supported_advertising_sets" && result.len() >= 2 && result[0] == 0 {
            println!("{{\"supported_advertising_sets\":{}}}", result[1]);
        }
    }
    Ok(())
}
