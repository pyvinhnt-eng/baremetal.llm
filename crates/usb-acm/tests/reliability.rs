use usb_acm::{ByteRing, ControlLineState, ControlPipe, DeviceEventKind, Event, SetupOutcome};

fn apply_event(pipe: &mut ControlPipe, raw: u32, expected: DeviceEventKind, reset: bool) {
    let Event::Device(event) = Event::decode(raw) else {
        panic!("expected device event for {raw:#010x}");
    };
    assert_eq!(event.kind, expected);
    assert_eq!(pipe.reset_on_event(event.kind), reset);
}

fn enumerate(pipe: &mut ControlPipe, address: u8) {
    assert_eq!(
        pipe.on_setup(&[0, 5, address, 0, 0, 0, 0, 0]),
        SetupOutcome::SetAddress(address)
    );
    pipe.status_complete();
    assert_eq!(
        pipe.on_setup(&[0, 9, 1, 0, 0, 0, 0, 0]),
        SetupOutcome::SetConfiguration(1)
    );
    pipe.status_complete();
    assert_eq!(
        pipe.on_setup(&[0x21, 0x22, 3, 0, 0, 0, 0, 0]),
        SetupOutcome::StatusIn
    );
    pipe.status_complete();
    assert_eq!(pipe.address(), address);
    assert_eq!(pipe.configured(), 1);
    assert_eq!(
        pipe.control_line(),
        ControlLineState {
            dtr: true,
            rts: true
        }
    );
}

#[test]
fn disconnect_and_reconnect_reenumerates_from_clean_control_state() {
    let mut pipe = ControlPipe::default();
    apply_event(&mut pipe, 0x0101, DeviceEventKind::Reset, true);
    apply_event(&mut pipe, 0x0201, DeviceEventKind::ConnectDone, false);
    enumerate(&mut pipe, 7);

    // Disconnect during SET_LINE_CODING's data stage, then receive another
    // disconnect and the reset/connect events for a new enumeration.
    assert_eq!(
        pipe.on_setup(&[0x21, 0x20, 0, 0, 0, 0, 7, 0]),
        SetupOutcome::DataOut { len: 7 }
    );
    for raw in [0x0001, 0x0001] {
        apply_event(&mut pipe, raw, DeviceEventKind::Disconnect, true);
        assert!(pipe.in_setup_phase());
        assert_eq!(pipe.address(), 0);
        assert_eq!(pipe.configured(), 0);
        assert_eq!(pipe.control_line(), ControlLineState::default());
    }
    apply_event(&mut pipe, 0x0101, DeviceEventKind::Reset, true);
    apply_event(&mut pipe, 0x0201, DeviceEventKind::ConnectDone, false);
    enumerate(&mut pipe, 11);
}

#[test]
fn tx_full_keeps_the_newest_bytes_in_fifo_order() {
    let mut ring = ByteRing::<4>::new();
    for byte in 1..=4 {
        assert!(!ring.push_drop_oldest(byte));
    }
    assert!(ring.push_drop_oldest(5));
    assert!(ring.push_drop_oldest(6));
    assert_eq!(ring.len(), 4);

    let mut packet = [0; 3];
    assert_eq!(ring.take_into(4, &mut packet), 3);
    assert_eq!(packet, [3, 4, 5]);
    assert_eq!(ring.take_into(4, &mut packet), 1);
    assert_eq!(packet[0], 6);
    assert!(ring.is_empty());
}

#[test]
fn rx_overflow_keeps_unread_bytes_and_accepts_input_after_drain() {
    let mut ring = ByteRing::<3>::new();
    for byte in 1..=3 {
        assert!(ring.push_drop_newest(byte));
    }
    assert!(!ring.push_drop_newest(4));
    assert_eq!(ring.pop(), Some(1));
    assert!(ring.push_drop_newest(5));
    assert_eq!(ring.pop(), Some(2));
    assert_eq!(ring.pop(), Some(3));
    assert_eq!(ring.pop(), Some(5));
    assert_eq!(ring.pop(), None);

    assert!(ring.push_drop_newest(6));
    ring.clear();
    assert_eq!(ring.pop(), None);
    assert!(ring.push_drop_newest(7));
    assert_eq!(ring.pop(), Some(7));
}
