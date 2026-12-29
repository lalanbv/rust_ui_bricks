//! 前景逐幀驅動的回環服務。兩端只連到本機臨時埠，不傳送使用者輸入或檔案。
use super::*;
use std::net::UdpSocket;

const ROOMS: [(&str, Cover, u8, &str); 3] = [
    ("海岸廳", Cover::Sea, 6, "09:30 – 10:30"),
    ("雪山廳", Cover::Snow, 10, "13:00 – 14:00"),
    ("極光廳", Cover::Aurora, 4, "15:30 – 16:30"),
];

#[derive(Default)]
pub(super) struct Loopback {
    endpoints: Option<(UdpSocket, UdpSocket)>,
    reservations: [Option<u64>; 9],
}

/// <summary>僅在本機交換固定長度的數值資料。非阻塞讀取未就緒時留到下一個畫面。</summary>
fn read<const N: usize>(socket: &UdpSocket) -> io::Result<Option<[u8; N]>> {
    let mut data = [0; N];
    match socket.recv(&mut data) {
        Ok(n) if n == N => Ok(Some(data)),
        Ok(_) => Err(io::ErrorKind::InvalidData.into()),
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
        Err(e) => Err(e),
    }
}

impl Loopback {
    /// <summary>每日每間會議室一個固定時段。服務端重新核對容量、時段、休館和占用狀態。</summary>
    fn handle(&mut self, data: [u8; 20]) -> [u8; 10] {
        let mut reply = [0; 10];
        reply[..8].copy_from_slice(&data[..8]);
        let (day, period, seats, selection) = (data[8], data[9], data[10], data[11]);
        if !(23..=25).contains(&day) || period > 2 || !(1..=12).contains(&seats) {
            return reply;
        }
        let mut key = [0; 8];
        key.copy_from_slice(&data[12..]);
        let key = u64::from_le_bytes(key);
        let first = (day - 23) * 3;
        let mut candidates = 0_u16;
        for (i, room) in ROOMS.iter().enumerate() {
            let id = first + i as u8;
            let session = if i == 0 { 1 } else { 2 };
            if (period != 0 && period != session) || seats > room.2 || matches!(id, 2 | 7 | 8) {
                continue;
            }
            let taken = &mut self.reservations[usize::from(id)];
            if selection == id && key != 0 && (taken.is_none() || *taken == Some(key)) {
                // 同一張訂單重送，回傳同一個時段收據，沒有第二次占用。
                *taken = Some(key);
                candidates |= 1 << id;
            } else if selection == u8::MAX && taken.is_none() {
                candidates |= 1 << id;
            }
        }
        // 最高位區分清單和預約回覆。低九位是固定日曆中實際回傳的時段。
        if selection != u8::MAX {
            candidates |= 1 << 15;
        }
        reply[8..].copy_from_slice(&candidates.to_le_bytes());
        reply
    }
}

impl BookingService for Loopback {
    /// <summary>查詢與確認都經過相同連線。回覆編號、日曆條件、時段與預約識別碼分欄傳輸。</summary>
    fn submit(&mut self, request: Request) -> io::Result<()> {
        if self.endpoints.is_none() {
            let client = UdpSocket::bind(("127.0.0.1", 0))?;
            let server = UdpSocket::bind(("127.0.0.1", 0))?;
            client.connect(server.local_addr()?)?;
            server.connect(client.local_addr()?)?;
            client.set_nonblocking(true)?;
            server.set_nonblocking(true)?;
            self.endpoints = Some((client, server));
        }
        let (client, _) = self.endpoints.as_ref().ok_or(io::ErrorKind::NotConnected)?;
        let mut data = [0; 20];
        data[..8].copy_from_slice(&request.id.to_le_bytes());
        let q = request.conditions;
        data[8..12].copy_from_slice(&[q.day, q.period as u8, q.seats, u8::MAX]);
        if let Operation::Reserve { slot, key } = request.operation {
            if slot >= 9 || key == 0 {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            data[11] = slot as u8;
            data[12..].copy_from_slice(&key.to_le_bytes());
        }
        client.send(&data)?;
        Ok(())
    }

    /// <summary>每輪至多處理一個請求、一個回覆。延遲抵達的封包仍帶原始編號。</summary>
    fn poll(&mut self) -> io::Result<Option<Reply>> {
        let (_, server) = self.endpoints.as_ref().ok_or(io::ErrorKind::NotConnected)?;
        if let Some(data) = read(server)? {
            let reply = self.handle(data);
            if let Some((_, server)) = &self.endpoints {
                server.send(&reply)?;
            }
        }
        let (client, _) = self.endpoints.as_ref().ok_or(io::ErrorKind::NotConnected)?;
        let Some(data) = read::<10>(client)? else {
            return Ok(None);
        };
        let mut id = [0; 8];
        id.copy_from_slice(&data[..8]);
        let mask = u16::from_le_bytes([data[8], data[9]]);
        let outcome = if mask & (1 << 15) != 0 {
            if mask == 1 << 15 {
                Outcome::Unavailable
            } else {
                Outcome::Booked(format!("RB-{:04}", mask.trailing_zeros() + 1))
            }
        } else {
            let mut rows = Vec::new();
            for id in 0_u32..9 {
                if mask & (1 << id) != 0 {
                    let (room, cover, capacity, time) = ROOMS[id as usize % 3];
                    rows.push(Slot {
                        id,
                        room: room.into(),
                        time: time.into(),
                        capacity,
                        cover,
                    });
                }
            }
            Outcome::Slots(rows)
        };
        Ok(Some(Reply {
            id: u64::from_le_bytes(id),
            outcome,
        }))
    }
}
