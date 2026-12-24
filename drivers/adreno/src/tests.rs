extern crate std;

use std::vec;
use std::vec::Vec;

use crate::addr::DeviceAddr;
use crate::decode::{check, Packet};
use crate::descriptor;
use crate::dispatch::*;
use crate::pm4::{op, type4_header, type7_header, Pm4Error, Stream};
use crate::registers::{self as regs, CsCntl0};
use crate::ring::*;
use crate::state::*;

/// Words produced by Mesa's headers: see `tests/mesa/generate.sh`.
mod mesa {
    include!("../tests/mesa/expected_words.rs");
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const fn at(a: u64) -> DeviceAddr {
    DeviceAddr(a)
}

const CODE: Buffer = Buffer {
    addr: at(0x10_0010_0000),
    size_bytes: 200 * 128,
};
const FENCE: DeviceAddr = at(0x10_0050_0000);
const A: u64 = 0x10_0020_0000;
const B: u64 = 0x10_0030_0000;

#[test]
fn headers_match_mesa() {
    for c in mesa::TYPE4_HEADERS.chunks(3) {
        assert_eq!(type4_header(c[0], c[1] as usize), Ok(c[2]), "{c:x?}");
    }
    for (op, c) in mesa::TYPE7_HEADERS.chunks(2).enumerate() {
        assert_eq!(type7_header(op as u8, op), Ok(c[0]));
        assert_eq!(type7_header(op as u8, 0x3fff - op), Ok(c[1]));
    }
}

fn add_metadata<'a>(immediates: &'a [u32], bindings: &'a [BindingKind]) -> ShaderMetadata<'a> {
    ShaderMetadata {
        full_regs: 2,
        half_regs: 0,
        branchstack: 0,
        merged_regs: true,
        early_preamble: false,
        thread128: true,
        constlen: 8,
        instrlen: 1,
        local_size: [64, 1, 1],
        shared_bytes: 0,
        private_bytes_per_fiber: 0,
        private_per_wave: false,
        workgroup_id_reg: Some(0xc0),
        local_id_reg: Some(0),
        imm_base_vec4: 0,
        immediates,
        length_const: Some(6),
        num_groups_const: None,
        push_const: None,
        bindings,
    }
}

const ADD_BINDINGS: [BindingKind; 3] = [
    BindingKind::ConstAddr { dword: 0 },
    BindingKind::ConstAddr { dword: 2 },
    BindingKind::ConstAddr { dword: 4 },
];
const ADD_IMMEDIATES: [u32; 10] = [0, 0, 0, 0, 0, 0, 0, 0, 0x1111_1111, 0x2222_2222];

fn add_buffers() -> [Buffer; 3] {
    let buf = |a| Buffer {
        addr: at(a),
        size_bytes: 4000,
    };
    [buf(A), buf(B), buf(0x10_0040_0040)]
}

fn add_request<'a>(shader: ShaderMetadata<'a>, buffers: &'a [Buffer], n: u32) -> Request<'a> {
    Request {
        shader,
        code: CODE,
        buffers,
        push: &[],
        grid: Grid::Elements(n),
        private: None,
        fence: FENCE,
        invalidate_before: true,
    }
}

fn first_difference(got: &[u32], want: &[u32]) {
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g, w, "dword {i}: {g:#010x} != Mesa {w:#010x}");
    }
    assert_eq!(got.len(), want.len());
}

#[test]
fn constant_only_add_matches_mesa() {
    let buffers = add_buffers();
    let req = add_request(add_metadata(&ADD_IMMEDIATES, &ADD_BINDINGS), &buffers, 1000);
    let mut words = [0; 512];
    let mut s = Stream::new(&mut words);
    let d = emit(&mut s, &req, None).unwrap();
    assert_eq!(
        d,
        Dispatch::Launched {
            dwords: s.len(),
            groups: [16, 1, 1]
        }
    );
    first_difference(s.words(), mesa::ADD_CONSTANTS);
    check(s.words(), |_| {}).unwrap();
}

#[test]
fn uav_ubo_private_and_3d_grid_match_mesa() {
    let bindings = [BindingKind::Uav, BindingKind::Ubo, BindingKind::Uav];
    let buffers = [
        Buffer {
            addr: at(A),
            size_bytes: 4000,
        },
        Buffer {
            addr: at(0x10_0060_0040),
            size_bytes: 72,
        },
        Buffer {
            addr: at(B),
            size_bytes: 0x20_0004,
        },
    ];
    let immediates = [1, 2, 3, 4, 5];
    let shader = ShaderMetadata {
        full_regs: 5,
        half_regs: 3,
        branchstack: 1,
        merged_regs: true,
        early_preamble: true,
        thread128: false,
        constlen: 130,
        instrlen: 200,
        local_size: [8, 4, 2],
        shared_bytes: 4096,
        private_bytes_per_fiber: 1024,
        private_per_wave: true,
        workgroup_id_reg: Some(0xc0),
        local_id_reg: Some(1),
        imm_base_vec4: 4,
        immediates: &immediates,
        length_const: None,
        num_groups_const: Some(40),
        push_const: None,
        bindings: &bindings,
    };
    let req = Request {
        shader,
        code: CODE,
        buffers: &buffers,
        push: &[],
        grid: Grid::Groups {
            counts: [2, 3, 4],
            dims: 3,
        },
        private: Some(Buffer {
            addr: at(0x10_0100_0000),
            size_bytes: 3 * 4 * 1024 * 1024,
        }),
        fence: FENCE,
        invalidate_before: false,
    };
    let mut words = [0; 512];
    let mut table = [0; 64];
    let mut s = Stream::new(&mut words);
    emit(
        &mut s,
        &req,
        Some(UavTable {
            words: &mut table,
            addr: at(0x10_0070_0000),
        }),
    )
    .unwrap();
    first_difference(s.words(), mesa::FULL_BINDINGS);
    first_difference(&table[..32], mesa::FULL_BINDINGS_TABLE);
    check(s.words(), |_| {}).unwrap();
}

#[test]
fn lengths_and_empty_grids() {
    let buffers = add_buffers();
    let meta = add_metadata(&ADD_IMMEDIATES, &ADD_BINDINGS);
    let mut words = [0; 512];
    for n in [1, 63, 64, 65, 127, 128, 129, 1_000_003] {
        let mut s = Stream::new(&mut words);
        let d = emit(&mut s, &add_request(meta, &buffers, n), None).unwrap();
        let Dispatch::Launched { groups, .. } = d else {
            panic!("{n}")
        };
        assert_eq!(groups, [n.div_ceil(64), 1, 1]);
        assert!(groups[0] * 64 >= n && (groups[0] - 1) * 64 < n);
        // The length constant carries n, not the rounded grid.
        let mut length = None;
        check(s.words(), |p| {
            if let Packet::Op {
                opcode: op::LOAD_STATE6_FRAG,
                payload,
            } = p
            {
                if (payload[0] >> 14) & 3 == 1 {
                    length = Some(payload[3 + 6]);
                }
            }
        })
        .unwrap();
        assert_eq!(length, Some(n));
    }
    let mut s = Stream::new(&mut words);
    assert_eq!(
        emit(&mut s, &add_request(meta, &buffers, 0), None),
        Ok(Dispatch::Empty)
    );
    assert!(s.is_empty());
    let no_length = ShaderMetadata {
        length_const: None,
        ..meta
    };
    assert_eq!(
        emit(&mut s, &add_request(no_length, &buffers, 65), None),
        Err(DispatchError::LengthConstant)
    );
    assert!(emit(&mut s, &add_request(no_length, &buffers, 64), None).is_ok());
}

#[test]
fn refusals_leave_the_stream_unchanged() {
    let buffers = add_buffers();
    let meta = add_metadata(&ADD_IMMEDIATES, &ADD_BINDINGS);
    let good = add_request(meta, &buffers, 100);
    let mut words = [0; 512];
    let full = {
        let mut s = Stream::new(&mut words);
        emit(&mut s, &good, None).unwrap();
        s.len()
    };
    // Every smaller buffer is refused whole.
    for cap in 0..full {
        let mut small = vec![0; cap];
        let mut s = Stream::new(&mut small);
        assert_eq!(
            emit(&mut s, &good, None),
            Err(DispatchError::Pm4(Pm4Error::Full))
        );
        assert!(s.is_empty());
    }
    let cases: [(Request<'_>, DispatchError); 8] = [
        (
            Request {
                code: Buffer {
                    size_bytes: 127,
                    ..CODE
                },
                ..good
            },
            DispatchError::Code,
        ),
        (
            Request {
                buffers: &buffers[..2],
                ..good
            },
            DispatchError::Bindings,
        ),
        (
            Request {
                fence: at(0),
                ..good
            },
            DispatchError::Pm4(Pm4Error::Address),
        ),
        (
            Request {
                shader: ShaderMetadata {
                    constlen: 1,
                    ..meta
                },
                ..good
            },
            DispatchError::Constants,
        ),
        (
            Request {
                shader: ShaderMetadata {
                    length_const: Some(0),
                    ..meta
                },
                ..good
            },
            DispatchError::Constants,
        ),
        (
            Request {
                shader: ShaderMetadata {
                    constlen: 257,
                    ..meta
                },
                ..good
            },
            DispatchError::Pm4(Pm4Error::Range),
        ),
        (
            Request {
                shader: ShaderMetadata {
                    local_size: [0, 1, 1],
                    ..meta
                },
                ..good
            },
            DispatchError::Grid,
        ),
        (
            Request {
                shader: ShaderMetadata {
                    private_bytes_per_fiber: 512,
                    ..meta
                },
                ..good
            },
            DispatchError::PrivateMemory,
        ),
    ];
    for (req, want) in cases {
        let mut s = Stream::new(&mut words);
        assert_eq!(emit(&mut s, &req, None), Err(want));
        assert!(s.is_empty());
    }
    let uav = [BindingKind::Uav];
    let one = [buffers[0]];
    let req = add_request(add_metadata(&[], &uav), &one, 64);
    let mut s = Stream::new(&mut words);
    assert_eq!(emit(&mut s, &req, None), Err(DispatchError::Table));
}

/// The add with its length in a push block gives the same words as Mesa: the
/// push block replaces the length constant, nothing else changes.
#[test]
fn push_block_add_matches_mesa() {
    let buffers = add_buffers();
    let shader = ShaderMetadata {
        length_const: None,
        push_const: Some(0),
        ..add_metadata(&ADD_IMMEDIATES, &ADD_BINDINGS)
    };
    let req = Request {
        push: &[0, 0, 0, 0, 0, 0, 1000],
        grid: Grid::Groups {
            counts: [16, 1, 1],
            dims: 1,
        },
        ..add_request(shader, &buffers, 0)
    };
    let mut words = [0; 512];
    let mut s = Stream::new(&mut words);
    emit(&mut s, &req, None).unwrap();
    first_difference(s.words(), mesa::ADD_CONSTANTS);
}

/// The constants a stream loads, by dword.
fn constants(words: &[u32]) -> std::collections::BTreeMap<u32, u32> {
    let mut out = std::collections::BTreeMap::new();
    check(words, |p| {
        if let Packet::Op {
            opcode: op::LOAD_STATE6_FRAG,
            payload,
        } = p
        {
            if (payload[0] >> 14) & 3 == 1 {
                let base = (payload[0] & 0x3fff) * 4;
                out.extend((base..).zip(payload[3..].iter().copied()));
            }
        }
    })
    .unwrap();
    out
}

/// Two-dimensional groups with three addresses and three scalars, as gemm.
#[test]
fn push_block_with_scalars_and_2d_groups() {
    let buffers = add_buffers();
    let shader = ShaderMetadata {
        constlen: 16,
        local_size: [8, 8, 1],
        length_const: None,
        push_const: Some(8),
        ..add_metadata(&[], &[])
    };
    let bindings = [
        BindingKind::ConstAddr { dword: 8 },
        BindingKind::ConstAddr { dword: 10 },
        BindingKind::ConstAddr { dword: 12 },
    ];
    let shader = ShaderMetadata {
        bindings: &bindings,
        ..shader
    };
    let push = [0, 0, 0, 0, 0, 0, 17, 0xffff_ffff, 0x8000_0000];
    let req = Request {
        push: &push,
        grid: Grid::Groups {
            counts: [5, 3, 1],
            dims: 3,
        },
        ..add_request(shader, &buffers, 0)
    };
    let mut words = [0; 512];
    let mut s = Stream::new(&mut words);
    assert_eq!(
        emit(&mut s, &req, None),
        Ok(Dispatch::Launched {
            dwords: s.len(),
            groups: [5, 3, 1]
        })
    );
    let got = constants(s.words());
    let want = [
        buffers[0].addr.lo(),
        buffers[0].addr.hi(),
        buffers[1].addr.lo(),
        buffers[1].addr.hi(),
        buffers[2].addr.lo(),
        buffers[2].addr.hi(),
        17,
        0xffff_ffff,
        0x8000_0000,
        0,
        0,
        0,
    ];
    assert_eq!(
        got.keys().copied().collect::<Vec<_>>(),
        (8..20).collect::<Vec<_>>()
    );
    assert_eq!(got.values().copied().collect::<Vec<_>>(), want);
}

#[test]
fn bad_push_blocks_are_refused() {
    let buffers = add_buffers();
    let meta = ShaderMetadata {
        length_const: None,
        push_const: Some(0),
        ..add_metadata(&[], &ADD_BINDINGS)
    };
    let mut words = [0; 512];
    let mut refused = |shader: ShaderMetadata<'_>, push: &[u32]| {
        let req = Request {
            push,
            ..add_request(shader, &buffers, 64)
        };
        let mut s = Stream::new(&mut words);
        assert_eq!(emit(&mut s, &req, None), Err(DispatchError::Constants));
        assert!(s.is_empty());
    };
    // A word in an address slot, low or high.
    refused(meta, &[1, 0, 0, 0, 0, 0, 64]);
    refused(meta, &[0, 0, 0, 0, 0, 1, 64]);
    // Missing, unexpected, too long, past constlen.
    refused(meta, &[]);
    refused(
        ShaderMetadata {
            push_const: None,
            ..meta
        },
        &[0],
    );
    refused(meta, &[0; MAX_PUSH_DWORDS + 1]);
    refused(
        ShaderMetadata {
            push_const: Some(28),
            ..meta
        },
        &[0; 5],
    );
    refused(
        ShaderMetadata {
            push_const: Some(u16::MAX),
            ..meta
        },
        &[0],
    );
    // A second writer of a push word.
    refused(
        ShaderMetadata {
            num_groups_const: Some(6),
            ..meta
        },
        &[0; 7],
    );
}

/// Random metadata must give a decodable stream or a clean refusal.
#[test]
fn random_dispatches_decode() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    let kinds = [
        BindingKind::Ubo,
        BindingKind::Uav,
        BindingKind::ConstAddr { dword: 0 },
    ];
    let mut launched = 0;
    for _ in 0..20_000 {
        let count = rng.below(5) as usize;
        let bindings: Vec<_> = (0..count)
            .map(|i| match kinds[rng.below(3) as usize] {
                BindingKind::ConstAddr { .. } => BindingKind::ConstAddr {
                    dword: (i * 2 + rng.below(3) as usize * 16) as u16,
                },
                k => k,
            })
            .collect();
        let buffers: Vec<_> = (0..count)
            .map(|_| Buffer {
                addr: at((1 + rng.below(1 << 20)) * 64),
                size_bytes: 4 * (1 + rng.below(1 << 16)) as u32,
            })
            .collect();
        let immediates: Vec<u32> = (0..rng.below(40)).map(|_| rng.next() as u32).collect();
        let constlen = rng.below(257) as u32;
        let shader = ShaderMetadata {
            full_regs: rng.below(64) as u32,
            half_regs: rng.below(64) as u32,
            branchstack: rng.next() as u32,
            constlen,
            instrlen: 1 + rng.below(200) as u32,
            local_size: [1 + rng.below(128) as u32, 1, 1],
            shared_bytes: rng.below(32 * 1024 + 1) as u32,
            imm_base_vec4: rng.below(64) as u32,
            length_const: (rng.below(2) == 0).then(|| rng.below(64) as u16),
            ..add_metadata(&immediates, &bindings)
        };
        let req = Request {
            invalidate_before: rng.below(2) == 0,
            ..add_request(shader, &buffers, rng.below(1 << 30) as u32)
        };
        let mut words = [0; 2048];
        let mut table = [0; 16 * 16];
        let mut s = Stream::new(&mut words);
        let table = UavTable {
            words: &mut table,
            addr: at(0x4000),
        };
        match emit(&mut s, &req, Some(table)) {
            Ok(Dispatch::Launched { dwords, .. }) => {
                assert_eq!(dwords, s.len());
                check(s.words(), |p| {
                    if let Packet::Op {
                        opcode: op::LOAD_STATE6_FRAG,
                        payload,
                    } = p
                    {
                        if (payload[0] >> 14) & 3 == 1 {
                            let end = (payload[0] & 0x3fff) + (payload[0] >> 22);
                            assert!(end <= constlen);
                        }
                    }
                })
                .unwrap();
                launched += 1;
            }
            _ => assert!(s.is_empty()),
        }
    }
    assert!(launched > 1000, "{launched}");
}

/// Every metadata field at and around the edges of its type: never a panic,
/// always a decodable stream or a clean refusal. Debug builds trap overflow.
#[test]
fn extreme_metadata_is_refused_or_encoded() {
    fn pick(rng: &mut Rng, ordinary: u32) -> u32 {
        match rng.below(64) {
            0 => u32::MAX - rng.below(4) as u32,
            1 => (1 << 30) - 1 + rng.below(3) as u32,
            2 => (1 << 31) - 1 + rng.below(3) as u32,
            3 => rng.next() as u32,
            _ => ordinary,
        }
    }
    fn pick16(rng: &mut Rng) -> Option<u16> {
        match rng.below(4) {
            0 => None,
            1 => Some(u16::MAX - rng.below(4) as u16),
            _ => Some(rng.below(32) as u16),
        }
    }
    let mut rng = Rng(0xd1b5_4a32_d192_ed03);
    let immediates = [7; 9];
    let (mut launched, mut refused) = (0, 0);
    for _ in 0..200_000 {
        let bindings = [
            BindingKind::ConstAddr {
                dword: pick16(&mut rng).unwrap_or(8),
            },
            BindingKind::Uav,
            BindingKind::Ubo,
        ];
        let buffers = [0; 3].map(|_| Buffer {
            addr: at(u64::from(pick(&mut rng, 0x4000))),
            size_bytes: pick(&mut rng, 256),
        });
        let m = add_metadata(&immediates, &bindings);
        let shader = ShaderMetadata {
            full_regs: pick(&mut rng, 4),
            half_regs: pick(&mut rng, 4),
            branchstack: pick(&mut rng, 2),
            constlen: pick(&mut rng, 16),
            instrlen: pick(&mut rng, 1),
            local_size: [pick(&mut rng, 64), pick(&mut rng, 1), pick(&mut rng, 1)],
            shared_bytes: pick(&mut rng, 0),
            private_bytes_per_fiber: pick(&mut rng, 0),
            imm_base_vec4: pick(&mut rng, 1),
            length_const: pick16(&mut rng),
            num_groups_const: pick16(&mut rng),
            push_const: pick16(&mut rng),
            ..m
        };
        let grid = if rng.below(2) == 0 {
            Grid::Elements(pick(&mut rng, 100))
        } else {
            Grid::Groups {
                counts: [pick(&mut rng, 2), pick(&mut rng, 1), pick(&mut rng, 1)],
                dims: pick(&mut rng, 3),
            }
        };
        let push = [pick(&mut rng, 0); 34];
        let req = Request {
            grid,
            push: &push[..if rng.below(2) == 0 {
                0
            } else {
                rng.below(35) as usize
            }],
            code: Buffer {
                addr: CODE.addr,
                size_bytes: pick(&mut rng, CODE.size_bytes),
            },
            private: Some(Buffer {
                addr: at(0x1_0000),
                size_bytes: pick(&mut rng, u32::MAX),
            }),
            ..add_request(shader, &buffers, 1)
        };
        let mut words = [0; 1024];
        let mut table = [0; 16];
        let mut s = Stream::new(&mut words);
        let table = UavTable {
            words: &mut table,
            addr: at(0x8000),
        };
        match emit(&mut s, &req, Some(table)) {
            Ok(Dispatch::Launched { .. }) => {
                check(s.words(), |_| {}).unwrap();
                launched += 1;
            }
            _ => {
                assert!(s.is_empty());
                refused += 1;
            }
        }
    }
    assert!(launched > 100 && refused > 100, "{launched} {refused}");

    // The reported case: a huge immediate base with a patch inside constlen.
    let buffers = add_buffers();
    for base in [1 << 30, u32::MAX] {
        let shader = ShaderMetadata {
            imm_base_vec4: base,
            ..add_metadata(&[], &ADD_BINDINGS)
        };
        let mut words = [0; 512];
        let mut s = Stream::new(&mut words);
        assert_eq!(
            emit(&mut s, &add_request(shader, &buffers, 64), None),
            Err(DispatchError::Constants)
        );
    }
}

/// Random packets survive an encode and decode round trip.
#[test]
fn random_packets_round_trip() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..3000 {
        let mut words = vec![0; 600];
        let mut s = Stream::new(&mut words);
        let mut want = Vec::new();
        for _ in 0..rng.below(8) {
            let values: Vec<u32> = (0..1 + rng.below(60)).map(|_| rng.next() as u32).collect();
            if rng.below(2) == 0 {
                let reg = 1 + rng.below(0x3ffff) as u32;
                s.regs(reg, &values).unwrap();
                want.push((true, reg, values));
            } else {
                // NOP accepts any payload length.
                s.pkt7(op::NOP, &values).unwrap();
                want.push((false, u32::from(op::NOP), values));
            }
        }
        let mut got = Vec::new();
        check(s.words(), |p| match p {
            Packet::Regs { reg, values } => got.push((true, reg, values.to_vec())),
            Packet::Op { opcode, payload } => {
                got.push((false, u32::from(opcode), payload.to_vec()))
            }
        })
        .unwrap();
        assert_eq!(got, want);
        // Any single flipped header bit is noticed.
        if !s.is_empty() {
            let bit = 1 << rng.below(32);
            let mut bad = s.words().to_vec();
            bad[0] ^= bit;
            let mut first = None;
            let r = check(&bad, |p| {
                first.get_or_insert(match p {
                    Packet::Regs { reg, values } => (true, reg, values.to_vec()),
                    Packet::Op { opcode, payload } => (false, u32::from(opcode), payload.to_vec()),
                });
            });
            assert!(r.is_err() || first.as_ref() != want.first());
        }
    }
}

#[test]
fn encoder_limits_and_fixed_packets() {
    let mut words = [0; 64];
    let mut s = Stream::new(&mut words);
    assert_eq!(s.regs(0, &[1]), Err(Pm4Error::Id));
    assert_eq!(s.regs(0x40000, &[1]), Err(Pm4Error::Id));
    assert_eq!(s.regs(1, &[]), Err(Pm4Error::Count));
    assert_eq!(s.regs(1, &[0; 127]), Err(Pm4Error::Count));
    assert_eq!(type7_header(0x80, 0), Err(Pm4Error::Id));
    assert_eq!(type7_header(1, 0x4000), Err(Pm4Error::Count));
    assert_eq!(s.pkt7(op::NOP, &[0; 64]), Err(Pm4Error::Full));
    assert_eq!(s.mem_write(at(2), &[1]), Err(Pm4Error::Address));
    assert_eq!(s.mem_write(at(4), &[]), Err(Pm4Error::Address));
    assert_eq!(s.mem_write(at(1 << 49), &[1]), Err(Pm4Error::Address));
    assert_eq!(s.indirect_buffer(at(4), 1 << 20), Err(Pm4Error::Range));
    assert!(s.is_empty());

    s.me_init().unwrap();
    s.leave_secure_mode().unwrap();
    s.mem_write(at(A), &[0xdead_beef]).unwrap();
    s.wait_for_me().unwrap();
    s.indirect_buffer(at(A), 10).unwrap();
    s.event_timestamp(4, at(A), 7, true).unwrap();
    s.nop(3).unwrap();
    check(s.words(), |_| {}).unwrap();
    assert_eq!(&s.words()[1..9], &[0x2f, 3, 0x2000_0000, 0, 0, 0, 0, 0]);
    assert_eq!(s.words()[s.len() - 7], 4 | (1 << 31));
}

#[test]
fn register_fields_are_range_checked() {
    let ok = CsCntl0 {
        half_regs: 63,
        full_regs: 63,
        branchstack: 1000,
        thread128: true,
        early_preamble: true,
        merged_regs: true,
    };
    assert_eq!((ok.encode().unwrap() >> 13) & 0x7f, 64);
    for bad in [
        CsCntl0 {
            half_regs: 64,
            ..ok
        },
        CsCntl0 {
            full_regs: 64,
            ..ok
        },
    ] {
        assert_eq!(bad.encode(), Err(Pm4Error::Range));
    }
    assert_eq!(regs::cs_cntl1(0, 0), Ok(1));
    assert_eq!(regs::cs_cntl1(32 * 1024, 256), Ok(31 | (2 << 5)));
    assert_eq!(regs::cs_cntl1(32 * 1024 + 1, 0), Err(Pm4Error::Range));
    assert_eq!(regs::cs_const_config(5), Ok(2 | 0x100));
    assert!(regs::cs_ndrange0(4, [1, 1, 1]).is_err());
    assert!(regs::cs_ndrange0(1, [1025, 1, 1]).is_err());
    assert!(regs::pvt_mem(511, false).is_err());
    assert!(regs::pvt_mem(256 * 512, false).is_err());
    assert!(descriptor::uav(at(A + 4), 4).is_err());
    assert!(descriptor::uav(at(A), 6).is_err());
    assert!(descriptor::uav(at(A), (1 << 27) + 4).is_err());
    assert!(descriptor::ubo(at(A), 0).is_err());
    assert!(descriptor::ubo(at(A), 0x8000 * 16).is_err());
    assert!(descriptor::ubo(at((1 << 49) - 64), 128).is_err());
}

/// A model GPU reads the ring as the hardware would; every submission must
/// arrive intact and in order across many wraps.
#[test]
fn random_ring_wrap_and_full() {
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for size in [16u32, 64, 1024] {
        let mut ring = Ring::new(size).unwrap();
        let mut mem = vec![0; size as usize];
        let mut rptr = 0u32;
        let mut pending: std::collections::VecDeque<Vec<u32>> = Default::default();
        let (mut full, mut sent, mut wraps) = (0, 0, 0);
        for step in 0..100_000u32 {
            if rng.below(3) != 0 {
                let mut block = vec![0; 1 + rng.below(u64::from(size) / 2) as usize];
                let n = block.len() - 1;
                let mut s = Stream::new(&mut block);
                s.pkt7_with(op::EXEC_CS, n, |i| step ^ i as u32).unwrap();
                let before = ring.wptr();
                match ring.push(&mut mem, rptr, &block) {
                    Ok(()) => {
                        sent += 1;
                        wraps += u32::from(ring.wptr() < before);
                        pending.push_back(block);
                    }
                    Err(RingError::Full) => full += 1,
                    // From this offset the padded block cannot ever fit.
                    Err(RingError::TooLarge) => {
                        assert!(size - before + block.len() as u32 >= size)
                    }
                    Err(e) => panic!("{e:?}"),
                }
            } else if rptr != ring.wptr() {
                // Consume one packet; NOPs are the padding.
                let header = mem[rptr as usize];
                let count = header & 0x3fff;
                let is_nop = (header >> 16) & 0x7f == u32::from(op::NOP);
                if !is_nop {
                    let want = pending.pop_front().unwrap();
                    let got = &mem[rptr as usize..(rptr + count + 1) as usize];
                    assert_eq!(got, &want[..]);
                }
                rptr = (rptr + count + 1) & (size - 1);
            }
        }
        assert!(
            sent > 1000 && wraps > 100 && full > 100,
            "{sent} {wraps} {full}"
        );
    }
}

#[test]
fn ring_limits() {
    assert!(Ring::new(12).is_err());
    assert!(Ring::new(8).is_err());
    let mut ring = Ring::new(16).unwrap();
    let mut mem = [0; 16];
    assert_eq!(ring.free(0), Ok(15));
    assert_eq!(ring.free(16), Err(RingError::Corrupt));
    assert_eq!(ring.push(&mut mem, 0, &[0; 16]), Err(RingError::TooLarge));
    assert_eq!(ring.push(&mut mem[..8], 0, &[0]), Err(RingError::Corrupt));
    let mut fences = Fences::new(5);
    let seq = ring
        .submit(&mut mem, 0, &mut fences, at(A), 4, FENCE)
        .unwrap();
    assert_eq!((seq, ring.wptr()), (6, SUBMIT_DWORDS as u32));
    check(&mem[..SUBMIT_DWORDS], |_| {}).unwrap();
    // A refused submission does not consume a fence number.
    assert_eq!(
        ring.submit(&mut mem, 0, &mut fences, at(A), 4, FENCE),
        Err(RingError::TooLarge)
    );
    assert_eq!(fences.issued(), 6);
}

#[test]
fn fences_wrap_and_reject_impossible_values() {
    let mut f = Fences::new(u32::MAX - 1);
    let a = f.issue().unwrap();
    let b = f.issue().unwrap();
    let c = f.issue().unwrap();
    assert_eq!((a, b, c), (u32::MAX, 0, 1));
    assert!(!f.passed(a));
    f.observe(b).unwrap();
    assert!(f.passed(a) && f.passed(b) && !f.passed(c));
    assert_eq!(f.observe(a), Err(BadFence(a)), "went backwards");
    assert_eq!(f.observe(2), Err(BadFence(2)), "never issued");
    f.observe(c).unwrap();
    assert_eq!(f.outstanding(), 0);
    for _ in 0..MAX_OUTSTANDING {
        f.issue().unwrap();
    }
    assert_eq!(f.issue(), Err(RingError::Busy));
}

struct Ticks(u64, u64);

impl Clock for Ticks {
    fn now_us(&mut self) -> u64 {
        self.0 += self.1;
        self.0
    }
}

#[test]
fn waits_are_bounded() {
    let mut f = Fences::new(0);
    let seq = f.issue().unwrap();
    let w = |f: &mut Fences, step, v: u32| wait(f, seq, &mut Ticks(0, step), || v, 100, 1000);
    assert_eq!(w(&mut f.clone(), 10, 0), Err(WaitError::Timeout));
    assert_eq!(w(&mut f.clone(), 0, 0), Err(WaitError::ClockStuck));
    assert_eq!(w(&mut f.clone(), 10, 9), Err(WaitError::Corrupt(9)));
    assert_eq!(w(&mut f, 1000, 1), Ok(()));
}

fn memory_ready() -> Gpu<MemoryReady> {
    Gpu::new()
        .discover(regs::A650_CHIP_ID)
        .unwrap()
        .resources(ResourceObservation {
            zap_region_reserved: true,
            cmd_db_mapped: true,
            thermal_reader_working: true,
        })
        .unwrap()
        .firmware(FirmwareObservation {
            sqe_version: 0x0170_0095,
            gmu_bytes: 1,
            zap_bytes: 1,
        })
        .unwrap()
        .power(PowerObservation {
            gpu_cx_gdsc_on: true,
            clocks_on: true,
        })
        .unwrap()
        .memory(MemoryObservation {
            smmu_context_enabled: true,
            smmu_fault_status: 0,
        })
        .unwrap()
}

fn cp_ready() -> Gpu<CommandProcessorReady> {
    memory_ready()
        .command_processor(CpObservation {
            gmu_booted: true,
            hfi_up: true,
            me_init_idle: true,
        })
        .unwrap()
}

fn authenticated() -> Gpu<FirmwareAuthenticated> {
    cp_ready()
        .authenticate(AuthObservation {
            scm_result: 0,
            secure_mode_left_idle: true,
        })
        .unwrap()
}

fn ready() -> Gpu<ComputeReady> {
    authenticated()
        .test_submission(TestObservation {
            expected: 7,
            read: 7,
            fence_passed: true,
        })
        .unwrap()
}

#[test]
fn states_need_evidence_and_faults_need_a_reset() {
    assert_eq!(
        Gpu::new().discover(0x0605_0001).unwrap_err(),
        Stopped::Faulted(Reason::WrongChip(0x0605_0001))
    );
    let power = Gpu::new()
        .discover(regs::A650_CHIP_ID)
        .unwrap()
        .resources(ResourceObservation {
            zap_region_reserved: true,
            cmd_db_mapped: false,
            thermal_reader_working: true,
        });
    assert_eq!(power.unwrap_err(), Stopped::Faulted(Reason::Resources));
    // Before the GMU can be running a fault is only a fault.
    assert_eq!(Gpu::new().fault(), Stopped::Faulted(Reason::Fault));
    assert_eq!(memory_ready().fault(), Stopped::Faulted(Reason::Fault));
    // From the command processor step on, nothing is known to be stopped.
    let started = Stopped::Quarantined(Reason::Fault);
    assert_eq!(cp_ready().fault(), started);
    assert_eq!(authenticated().fault(), started);
    assert_eq!(ready().fault(), started);
    for (gmu_booted, hfi_up, me_init_idle) in [
        (false, true, true),
        (true, false, true),
        (true, true, false),
    ] {
        let r = memory_ready().command_processor(CpObservation {
            gmu_booted,
            hfi_up,
            me_init_idle,
        });
        assert_eq!(
            r.unwrap_err(),
            Stopped::Quarantined(Reason::CommandProcessor)
        );
    }
    for (scm_result, secure_mode_left_idle) in [(-1, true), (0, false)] {
        let r = cp_ready().authenticate(AuthObservation {
            scm_result,
            secure_mode_left_idle,
        });
        assert_eq!(
            r.unwrap_err(),
            Stopped::Quarantined(Reason::Authentication(scm_result))
        );
    }
    for (read, fence_passed, reason) in [
        (8, true, Reason::TestSubmission),
        (7, false, Reason::UncertainCompletion),
    ] {
        let r = authenticated().test_submission(TestObservation {
            expected: 7,
            read,
            fence_passed,
        });
        assert_eq!(r.unwrap_err(), Stopped::Quarantined(reason));
    }
    let q = ready().uncertain();
    assert!(matches!(q, Stopped::Quarantined(_)));
    let reset = ResetObservation {
        gmu_forced_off: true,
        gx_collapsed: true,
        cx_collapsed: true,
        smmu_context_disabled: true,
    };
    let q = q
        .full_reset(ResetObservation {
            cx_collapsed: false,
            ..reset
        })
        .unwrap_err();
    assert_eq!(q.reason(), Reason::UncertainCompletion);
    assert!(q.full_reset(reset).is_ok());
}

/// The add with its two inputs as texel buffers gives Mesa's words and table.
#[test]
fn texel_buffers_match_mesa() {
    let bindings = [
        BindingKind::Texel,
        BindingKind::ConstAddr { dword: 0 },
        BindingKind::Texel,
    ];
    let buffers = [
        Buffer {
            addr: at(A),
            size_bytes: 4000,
        },
        Buffer {
            addr: at(0x10_0040_0040),
            size_bytes: 4000,
        },
        Buffer {
            addr: at(0x10_0030_0040),
            size_bytes: 0x20_0010,
        },
    ];
    let mut meta = add_metadata(&[], &bindings);
    meta.length_const = None;
    let req = Request {
        grid: Grid::Groups {
            counts: [16, 1, 1],
            dims: 1,
        },
        ..add_request(meta, &buffers, 1024)
    };
    let mut table = [!0u32; 48];
    let mut words = [0; 512];
    let mut s = Stream::new(&mut words);
    let uav_table = UavTable {
        words: &mut table,
        addr: at(0x10_0070_0000),
    };
    emit(&mut s, &req, Some(uav_table)).unwrap();
    first_difference(s.words(), mesa::TEXEL_BINDINGS);
    check(s.words(), |_| {}).unwrap();
    assert_eq!(&table[..40], mesa::TEXEL_BINDINGS_TABLE);
    assert_eq!(&table[40..], [!0; 8]);
    // No table, a short one, a misaligned size: nothing is written.
    let mut s = Stream::new(&mut words);
    assert_eq!(emit(&mut s, &req, None), Err(DispatchError::Table));
    let short = UavTable {
        words: &mut table[..39],
        addr: at(0x10_0070_0000),
    };
    assert_eq!(emit(&mut s, &req, Some(short)), Err(DispatchError::Table));
    let mut odd = buffers;
    odd[0].size_bytes = 4004;
    let bad = Request {
        buffers: &odd,
        ..req
    };
    assert_eq!(
        emit(&mut s, &bad, None),
        Err(DispatchError::Pm4(Pm4Error::Range))
    );
    assert!(s.words().is_empty());
}
