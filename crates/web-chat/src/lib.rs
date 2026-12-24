//! The chat's web page, served by the phone to the computer at the other end of
//! its USB cable.
//!
//! The phone is a network card with one address and gives the computer another
//! ([`dhcp`]); it names no router and no name server, so the computer's other
//! connections stay as they are. [`server`] answers HTTP ([`http`]) on smoltcp.
//! Everything but the page itself needs the code that is on the phone's screen.
//!
//! No hardware and no model here: frames go through [`server::Link`], and what
//! the page asks for is an [`server::Ask`] that the caller answers.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod dhcp;
pub mod http;
pub mod server;

pub use server::{
    Ask, Link, Media, Picture, Server, Ticket, HOST_IP, MAX_PIXELS, MAX_SAMPLES, PHONE_IP,
};
