//! Messages over a QUIC stream: the length in four bytes and then JSON.
use crate::{Done, identity::{Gate, Identity}, tls};
use serde::{Serialize, de::DeserializeOwned};
use std::{net::SocketAddr, sync::Arc};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// What a phone may send at once. It is text: nothing here needs more.
pub(crate) const ASK: usize = 1024 * 1024;
/// Enough for a 24 MB video or document encoded in base64 inside JSON.
pub(crate) const REPLY: usize = 36 * 1024 * 1024;

pub(crate) async fn read<T: DeserializeOwned>(stream: &mut quinn::RecvStream, limit: usize) -> Done<T> {
    let size = stream.read_u32().await.map_err(|_| t!("Se cortó la conexión."))? as usize;
    if size == 0 || size > limit {
        return Err(t!("El mensaje es demasiado grande.").into());
    }
    let mut bytes = vec![0; size];
    stream.read_exact(&mut bytes).await.map_err(|_| t!("Se cortó la conexión."))?;
    serde_json::from_slice(&bytes).map_err(|_| t!("El mensaje no se entiende.").into())
}

pub(crate) async fn write<T: Serialize>(stream: &mut quinn::SendStream, value: &T, limit: usize) -> Done<()> {
    let bytes = serde_json::to_vec(value).map_err(|_| t!("El mensaje no se puede enviar."))?;
    if bytes.len() > limit {
        return Err(t!("El mensaje es demasiado grande.").into());
    }
    stream.write_u32(bytes.len() as u32).await.map_err(|_| t!("Se cortó la conexión."))?;
    stream.write_all(&bytes).await.map_err(|_| t!("Se cortó la conexión.").into())
}

pub(crate) fn listen(identity: &Identity, gate: Gate, at: SocketAddr) -> Done<quinn::Endpoint> {
    let open = || -> std::io::Result<std::net::UdpSocket> {
        let socket = socket2::Socket::new(socket2::Domain::for_address(at), socket2::Type::DGRAM, Some(socket2::Protocol::UDP))?;
        // Windows keeps IPv6 sockets to IPv6 unless told: one socket takes both everywhere.
        if at.is_ipv6() {
            socket.set_only_v6(false)?;
        }
        socket.bind(&at.into())?;
        socket.set_nonblocking(true)?;
        Ok(socket.into())
    };
    let socket = open().map_err(|_| tf!("El puerto {} está ocupado.", at.port()))?;
    quinn::Endpoint::new(quinn::EndpointConfig::default(), Some(tls::server(identity, gate)?), socket, Arc::new(quinn::TokioRuntime))
        .map_err(|_| t!("No se pudo escuchar en la red.").into())
}
