//! Linux-only, bounded, read-only GATT fixture for qualifying two radio identities.
//! These identities are local test fixtures, not remote Canada peripherals.
#[cfg(not(target_os = "linux"))]
compile_error!("This qualification fixture requires Linux Bluetooth HCI sockets");
use std::{
    collections::{HashMap, VecDeque},
    env, io, mem,
    os::raw::{c_int, c_void},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
static RUN: AtomicBool = AtomicBool::new(true);
extern "C" fn stop(_: c_int) {
    RUN.store(false, Ordering::Relaxed);
}
#[repr(C)]
struct SockAddrHci {
    family: u16,
    device: u16,
    channel: u16,
}
#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}
extern "C" {
    fn socket(d: c_int, t: c_int, p: c_int) -> c_int;
    fn bind(fd: c_int, a: *const c_void, n: u32) -> c_int;
    fn read(fd: c_int, b: *mut c_void, n: usize) -> isize;
    fn write(fd: c_int, b: *const c_void, n: usize) -> isize;
    fn poll(p: *mut PollFd, n: usize, t: c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
}
struct Hci {
    fd: c_int,
    pending: VecDeque<Vec<u8>>,
}
impl Drop for Hci {
    fn drop(&mut self) {
        unsafe {
            close(self.fd);
        }
    }
}
impl Hci {
    fn open(index: u16) -> io::Result<Self> {
        let fd = unsafe { socket(31, 3 | 0x80000, 1) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let this = Self {
            fd,
            pending: VecDeque::new(),
        };
        let a = SockAddrHci {
            family: 31,
            device: index,
            channel: 1,
        };
        if unsafe {
            bind(
                fd,
                &a as *const _ as *const c_void,
                mem::size_of_val(&a) as u32,
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(this)
    }
    fn send(&self, p: &[u8]) -> io::Result<()> {
        if unsafe { write(self.fd, p.as_ptr() as *const c_void, p.len()) } != p.len() as isize {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    fn recv_wire(&self, timeout: i32) -> io::Result<Option<Vec<u8>>> {
        let mut p = PollFd {
            fd: self.fd,
            events: 1,
            revents: 0,
        };
        let rc = unsafe { poll(&mut p, 1, timeout) };
        if rc < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                return Ok(None);
            }
            return Err(e);
        }
        if p.revents & 1 == 0 {
            return Ok(None);
        }
        let mut b = vec![0u8; 4096];
        let n = unsafe { read(self.fd, b.as_mut_ptr() as *mut c_void, b.len()) };
        if n <= 0 {
            return Err(io::Error::last_os_error());
        }
        b.truncate(n as usize);
        Ok(Some(b))
    }
    fn recv(&mut self) -> io::Result<Option<Vec<u8>>> {
        if let Some(p) = self.pending.pop_front() {
            Ok(Some(p))
        } else {
            self.recv_wire(500)
        }
    }
    fn command(&mut self, op: u16, args: &[u8]) -> io::Result<Vec<u8>> {
        if args.len() > 255 {
            return Err(io::Error::other("command too large"));
        }
        let mut p = vec![1, op as u8, (op >> 8) as u8, args.len() as u8];
        p.extend(args);
        self.send(&p)?;
        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline {
            let Some(p) = self.recv_wire(500)? else {
                continue;
            };
            if p.len() >= 7 && p[0] == 4 && p[1] == 14 && le(&p[4..6]) == op {
                println!(
                    "{{\"event\":\"command\",\"opcode\":{op},\"status\":{}}}",
                    p[6]
                );
                if p[6] != 0 {
                    return Err(io::Error::other(format!(
                        "HCI opcode {op:04x} failed status {:02x}",
                        p[6]
                    )));
                }
                return Ok(p[7..].to_vec());
            }
            if p.len() >= 7 && p[0] == 4 && p[1] == 15 && le(&p[5..7]) == op {
                if p[3] != 0 {
                    return Err(io::Error::other(format!(
                        "HCI opcode {op:04x} failed status {:02x}",
                        p[3]
                    )));
                }
                continue;
            }
            if self.pending.len() >= 256 {
                return Err(io::Error::other("controller event queue overflow"));
            }
            self.pending.push_back(p);
        }
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            format!("HCI command {op:04x} timed out"),
        ))
    }
}
fn le(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}
fn service_uuid() -> Vec<u8> {
    0xe17e0001335e4b80a841d37bf0e8a001u128
        .to_le_bytes()
        .to_vec()
}
fn characteristic_uuid() -> Vec<u8> {
    0xe17e0002335e4b80a841d37bf0e8a001u128
        .to_le_bytes()
        .to_vec()
}
fn name(id: u8) -> Vec<u8> {
    format!("Extenda Test {}", if id == 0 { 'A' } else { 'B' }).into_bytes()
}
fn short(n: u16) -> Vec<u8> {
    n.to_le_bytes().to_vec()
}
fn attributes(id: u8) -> Vec<(u16, Vec<u8>, Vec<u8>)> {
    let mut custom_decl = vec![2, 8, 0];
    custom_decl.extend(characteristic_uuid());
    vec![
        (1, short(0x2800), short(0x1800)),
        (2, short(0x2803), vec![2, 3, 0, 0, 0x2a]),
        (3, short(0x2a00), name(id)),
        (4, short(0x2803), vec![2, 5, 0, 1, 0x2a]),
        (5, short(0x2a01), vec![0, 0]),
        (6, short(0x2800), service_uuid()),
        (7, short(0x2803), custom_decl),
        (
            8,
            characteristic_uuid(),
            format!("identity={}", if id == 0 { 'A' } else { 'B' }).into_bytes(),
        ),
    ]
}
fn att_error(op: u8, handle: u16, code: u8) -> Vec<u8> {
    vec![1, op, handle as u8, (handle >> 8) as u8, code]
}
fn att(id: u8, p: &[u8]) -> Option<Vec<u8>> {
    let &op = p.first()?;
    let attrs = attributes(id);
    let handle = if p.len() >= 3 { le(&p[1..3]) } else { 0 };
    if op == 2 && p.len() == 3 {
        return Some(vec![3, 23, 0]);
    }
    if op == 4 || op == 6 || op == 8 || op == 0x10 {
        if p.len() < 5 {
            return Some(att_error(op, 0, 4));
        }
        let start = le(&p[1..3]);
        let end = le(&p[3..5]);
        if start == 0 || start > end {
            return Some(att_error(op, start, 1));
        }
        let mut out = Vec::new();
        match op {
            4 => {
                for (h, t, _) in &attrs {
                    if *h < start || *h > end {
                        continue;
                    }
                    let format = if t.len() == 2 { 1 } else { 2 };
                    if out.is_empty() {
                        out = vec![5, format]
                    }
                    if out[1] != format || out.len() + 2 + t.len() > 23 {
                        break;
                    }
                    out.extend(h.to_le_bytes());
                    out.extend(t)
                }
            }
            6 => {
                if p.len() < 7 {
                    return Some(att_error(op, start, 4));
                }
                out.push(7);
                for (h, t, v) in &attrs {
                    if *h >= start
                        && *h <= end
                        && t.as_slice() == &p[5..7]
                        && v.as_slice() == &p[7..]
                    {
                        if out.len() + 4 > 23 {
                            break;
                        }
                        out.extend(h.to_le_bytes());
                        out.extend(if *h == 1 { 5u16 } else { 8u16 }.to_le_bytes())
                    }
                }
                if out.len() == 1 {
                    out.clear()
                }
            }
            8 => {
                if p.len() != 7 && p.len() != 21 {
                    return Some(att_error(op, start, 4));
                }
                for (h, t, v) in &attrs {
                    if *h < start || *h > end || t.as_slice() != &p[5..] {
                        continue;
                    }
                    let len = (2 + v.len()).min(21);
                    if out.is_empty() {
                        out = vec![9, len as u8]
                    }
                    if out[1] as usize != len || out.len() + len > 23 {
                        break;
                    }
                    out.extend(h.to_le_bytes());
                    out.extend(&v[..len - 2])
                }
            }
            0x10 => {
                if p.len() != 7 || le(&p[5..7]) != 0x2800 {
                    return Some(att_error(op, start, 0x10));
                }
                for (h, t, v) in &attrs {
                    if *h < start || *h > end || t != &short(0x2800) {
                        continue;
                    }
                    let len = 4 + v.len();
                    if out.is_empty() {
                        out = vec![0x11, len as u8]
                    }
                    if out[1] as usize != len || out.len() + len > 23 {
                        break;
                    }
                    out.extend(h.to_le_bytes());
                    out.extend(if *h == 1 { 5u16 } else { 8u16 }.to_le_bytes());
                    out.extend(v)
                }
            }
            _ => unreachable!(),
        }
        return Some(if out.is_empty() {
            att_error(op, start, 0x0a)
        } else {
            out
        });
    }
    if op == 0x0a || op == 0x0c {
        if p.len() != if op == 0x0a { 3 } else { 5 } {
            return Some(att_error(op, handle, 4));
        }
        let Some((_, _, v)) = attrs.iter().find(|(h, _, _)| *h == handle) else {
            return Some(att_error(op, handle, 1));
        };
        let offset = if op == 0x0c { le(&p[3..5]) as usize } else { 0 };
        if offset > v.len() {
            return Some(att_error(op, handle, 7));
        }
        let mut out = vec![if op == 0x0a { 0x0b } else { 0x0d }];
        out.extend(&v[offset..(offset + 22).min(v.len())]);
        return Some(out);
    }
    if op == 0x52 || op == 0x1e {
        return None;
    }
    Some(att_error(op, handle, if op == 0x12 { 3 } else { 6 }))
}
#[derive(Default)]
struct Connection {
    identity: Option<u8>,
    peer: Option<[u8; 7]>,
    rx: Vec<u8>,
    waiting: VecDeque<(u16, Vec<u8>)>,
}
fn enqueue(out: &mut VecDeque<Vec<u8>>, handle: u16, cid: u16, p: &[u8]) {
    let mut packet = vec![2];
    packet.extend((handle | 0x2000).to_le_bytes());
    packet.extend(((p.len() + 4) as u16).to_le_bytes());
    packet.extend((p.len() as u16).to_le_bytes());
    packet.extend(cid.to_le_bytes());
    packet.extend(p);
    out.push_back(packet);
}
fn l2cap(out: &mut VecDeque<Vec<u8>>, handle: u16, id: u8, cid: u16, data: &[u8]) {
    if cid == 4 {
        if let Some(response) = att(id, data) {
            println!("{{\"event\":\"att\",\"identity\":{},\"handle\":{handle},\"request_hex\":\"{}\",\"response_hex\":\"{}\"}}",id,hex(data),hex(&response));
            enqueue(out, handle, 4, &response)
        }
    } else if cid == 6 && data.first() == Some(&1) {
        enqueue(out, handle, 6, &[5, 5]);
    } else if cid == 5 && data.len() >= 4 {
        let code = data[0];
        let ident = data[1];
        if code == 0x12 {
            enqueue(out, handle, 5, &[0x13, ident, 2, 0, 0, 0])
        } else if code == 0x13 || code == 1 {
            // Responses and Command Reject do not themselves receive a reply.
        } else {
            enqueue(out, handle, 5, &[1, ident, 2, 0, 0, 0])
        }
    }
}
fn configure(hci: &mut Hci, extended: bool) -> io::Result<usize> {
    hci.command(0x0c03, &[])?;
    hci.command(0x0c01, &[0xff, 0xff, 0xfb, 0xff, 0x07, 0xf8, 0xbf, 0x3d])?;
    hci.command(0x2001, &[0xff, 0xff, 0xff, 0, 0, 0, 0, 0])?;
    hci.command(0x0c6d, &[1, 0])?;
    hci.command(0x2005, &[0xcc, 0, 0x10, 0xda, 0xea, 0xc2])?;
    let sets = hci.command(0x203b, &[])?;
    if sets.first().copied().unwrap_or(0) < 2 {
        return Err(io::Error::other(
            "controller has fewer than two advertising sets",
        ));
    }
    let le_buffer = hci.command(0x2002, &[])?;
    let credits = if le_buffer.len() >= 3 && le_buffer[2] > 0 {
        le_buffer[2] as usize
    } else {
        let b = hci.command(0x1005, &[])?;
        if b.len() < 7 {
            return Err(io::Error::other("invalid controller buffer size"));
        }
        le(&b[3..5]) as usize
    };
    if credits == 0 {
        return Err(io::Error::other("controller has no ACL credits"));
    }
    for id in 0..2u8 {
        let params = vec![
            id,
            if extended { 1 } else { 0x13 },
            0,
            0xbc,
            2,
            0,
            0xbc,
            2,
            0,
            7,
            1,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x7f,
            1,
            0,
            1,
            id,
            0,
        ];
        hci.command(0x2036, &params)?;
        hci.command(
            0x2035,
            &[
                id,
                if id == 0 { 0xa1 } else { 0xb1 },
                0,
                0x10,
                0xda,
                0xea,
                0xc2,
            ],
        )?;
        let mut adv = vec![2, 1, 6, 17, 7];
        adv.extend(service_uuid());
        if extended {
            let n = name(id);
            adv.extend([n.len() as u8 + 1, 9]);
            adv.extend(n);
        }
        let mut data = vec![id, 3, 1, adv.len() as u8];
        data.extend(adv);
        hci.command(0x2037, &data)?;
        let n = name(id);
        let mut scan = vec![id, 3, 1, (n.len() + 2) as u8, (n.len() + 1) as u8, 9];
        scan.extend(n);
        if !extended {
            hci.command(0x2038, &scan)?;
        }
    }
    hci.command(0x2039, &[1, 2, 0, 0, 0, 0, 1, 0, 0, 0])?;
    println!("{{\"event\":\"ready\",\"fixture\":true,\"advertising_sets\":{},\"acl_credits\":{credits},\"names\":[\"Extenda Test A\",\"Extenda Test B\"],\"addresses\":[\"C2:EA:DA:10:00:A1\",\"C2:EA:DA:10:00:B1\"]}}",sets[0]);
    Ok(credits)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        signal(2, stop);
        signal(15, stop);
    }
    let mut args = env::args().skip(1);
    let index = args.next().unwrap_or_else(|| "0".into()).parse()?;
    let seconds = args
        .next()
        .unwrap_or_else(|| "900".into())
        .parse::<u64>()?
        .min(1800);
    let mut hci = Hci::open(index)?;
    let mode = args.next().unwrap_or_else(|| "legacy".into());
    let directed = mode == "directed";
    let extended = match mode.as_str() {
        "legacy" | "directed" => false,
        "extended" => true,
        _ => return Err("mode must be legacy, extended or directed".into()),
    };
    let max_credits = configure(&mut hci, extended)?;
    let mut credits = max_credits;
    let mut links: HashMap<u16, Connection> = HashMap::new();
    let mut outgoing = VecDeque::new();
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while RUN.load(Ordering::Relaxed) && Instant::now() < deadline {
        if let Some(p) = hci.recv()? {
            if p.len() >= 3 && p[0] == 4 {
                match p[1] {
                    0x13 => {
                        if p.len() >= 4 {
                            for n in 0..p[3] as usize {
                                let pos = 4 + n * 4;
                                if p.len() >= pos + 4 {
                                    credits = (credits + le(&p[pos + 2..pos + 4]) as usize)
                                        .min(max_credits)
                                }
                            }
                        }
                    }
                    5 => {
                        if p.len() >= 7 {
                            let handle = le(&p[4..6]);
                            let old = links.remove(&handle);
                            println!(
                                "{{\"event\":\"disconnected\",\"handle\":{handle},\"reason\":{}}}",
                                p[6]
                            );
                            if let Some(id) = old.and_then(|l| l.identity) {
                                hci.command(0x2039, &[1, 1, id, 0, 0, 0])?;
                            }
                        }
                    }
                    0x3e => {
                        if p.len() >= 4 {
                            match p[3] {
                                1 | 0x0a => {
                                    if p.len() >= 8 {
                                        println!("{{\"event\":\"connection_complete\",\"status\":{},\"handle\":{}}}",p[4],le(&p[5..7]));
                                        if p[4] == 0 {
                                            let handle = le(&p[5..7]);
                                            if p.len() >= 15 {
                                                links.entry(handle).or_default().peer =
                                                    Some(p[8..15].try_into().unwrap());
                                            }
                                            println!("{{\"event\":\"connected\",\"handle\":{handle},\"role\":{},\"active_links\":{},\"parameters_hex\":\"{}\"}}",p[7],links.len(),hex(&p[8..]));
                                        }
                                    }
                                }
                                0x12 => {
                                    if p.len() >= 9 {
                                        let id = p[5];
                                        let handle = le(&p[6..8]);
                                        println!("{{\"event\":\"advertising_set_terminated\",\"status\":{},\"identity\":{id},\"connection_handle\":{handle}}}",p[4]);
                                        if p[4] == 0 && id < 2 && handle != 0xffff {
                                            let conn = links.entry(handle).or_default();
                                            conn.identity = Some(id);
                                            let peer = conn.peer;
                                            println!("{{\"event\":\"identity_bound\",\"identity\":{id},\"handle\":{handle}}}");
                                            // Leave room for the other advertiser/connection and
                                            // avoid identical connection intervals on the phone.
                                            enqueue(
                                                &mut outgoing,
                                                handle,
                                                5,
                                                &[0x12, 0x71, 8, 0, 80, 0, 96, 0, 0, 0, 0xf4, 1],
                                            );
                                            while let Some((cid, data)) = conn.waiting.pop_front() {
                                                l2cap(&mut outgoing, handle, id, cid, &data)
                                            }
                                            for other in 0..2u8 {
                                                if other != id
                                                    && !links
                                                        .values()
                                                        .any(|c| c.identity == Some(other))
                                                {
                                                    hci.command(0x2039, &[0, 1, other, 0, 0, 0])?;
                                                    if directed {
                                                        if let Some(peer) = peer {
                                                            hci.command(0x2037, &[other, 3, 1, 0])?;
                                                            hci.command(0x2038, &[other, 3, 1, 0])?;
                                                            let mut params = vec![
                                                                other, 0x15, 0, 0xbc, 2, 0, 0xbc,
                                                                2, 0, 7, 1,
                                                            ];
                                                            params.extend(peer);
                                                            params.extend([
                                                                0, 0x7f, 1, 0, 1, other, 0,
                                                            ]);
                                                            hci.command(0x2036, &params)?;
                                                            println!("{{\"event\":\"directed_advertiser\",\"identity\":{other}}}");
                                                        }
                                                    }
                                                    hci.command(0x2039, &[1, 1, other, 0, 0, 0])?;
                                                    println!("{{\"event\":\"unconnected_advertiser_restarted\",\"identity\":{other}}}");
                                                }
                                            }
                                        }
                                    }
                                }
                                6 => {
                                    if p.len() >= 14 {
                                        let mut reply = p[4..14].to_vec();
                                        reply.extend([0, 0, 0, 0]);
                                        hci.command(0x2020, &reply)?;
                                    }
                                }
                                5 => {
                                    if p.len() >= 6 {
                                        hci.command(0x201b, &p[4..6])?;
                                    }
                                }
                                _ => println!(
                                    "{{\"event\":\"le_meta\",\"packet_hex\":\"{}\"}}",
                                    hex(&p)
                                ),
                            }
                        }
                    }
                    _ => {}
                }
            } else if p.len() >= 5 && p[0] == 2 {
                let flags = le(&p[1..3]);
                let handle = flags & 0xfff;
                let pb = (flags >> 12) & 3;
                let n = le(&p[3..5]) as usize;
                if p.len() != 5 + n {
                    return Err("invalid ACL length".into());
                }
                let conn = links.entry(handle).or_default();
                if pb != 1 {
                    conn.rx.clear()
                }
                conn.rx.extend(&p[5..]);
                if conn.rx.len() > 2048 {
                    return Err("L2CAP receive bound exceeded".into());
                }
                if conn.rx.len() >= 4 {
                    let len = le(&conn.rx[..2]) as usize;
                    if conn.rx.len() >= len + 4 {
                        let cid = le(&conn.rx[2..4]);
                        let data = conn.rx[4..4 + len].to_vec();
                        conn.rx.clear();
                        if let Some(id) = conn.identity {
                            l2cap(&mut outgoing, handle, id, cid, &data)
                        } else {
                            if conn.waiting.len() >= 8 {
                                return Err("unrouted request queue exceeded".into());
                            }
                            conn.waiting.push_back((cid, data));
                        }
                    }
                }
            }
        }
        if outgoing.len() > 64 {
            return Err("outgoing ACL queue exceeded".into());
        }
        while credits > 0 {
            let Some(p) = outgoing.pop_front() else { break };
            hci.send(&p)?;
            credits -= 1;
        }
    }
    let _ = hci.command(0x2039, &[0, 0]);
    let _ = hci.command(0x0c03, &[]);
    println!("{{\"event\":\"stopped\"}}");
    Ok(())
}
