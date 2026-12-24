//! The secure-world calls that authenticate the ZAP shader
//! (`FIRMWARE.md`, "The PAS calls"). Argument building only; the caller of
//! [`Scm`] performs the SMC. A refusal is final.

/// SCM service of the PIL calls.
pub const SVC_PIL: u8 = 0x02;
pub const CMD_INIT_IMAGE: u8 = 0x01;
pub const CMD_MEM_SETUP: u8 = 0x02;
pub const CMD_AUTH_AND_RESET: u8 = 0x05;
/// PAS id of the ZAP shader.
pub const PAS_ID_ZAP: u64 = 13;
/// The reserved region the ZAP image is loaded into.
pub const ZAP_REGION: (u64, u32) = (0x8681_a000, 0x2000);

/// One call: owner SIP, service [`SVC_PIL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasCall {
    pub command: u8,
    args: [u64; 3],
    count: usize,
}

impl PasCall {
    pub fn args(&self) -> &[u64] {
        self.args.get(..self.count).unwrap_or(&[])
    }

    /// The word after the function id: the number of arguments, and that the
    /// second one of `INIT_IMAGE` is a buffer the secure world may write.
    pub const fn arg_info(&self) -> u64 {
        let buffer = if self.command == CMD_INIT_IMAGE {
            2 << 6
        } else {
            0
        };
        self.count as u64 | buffer
    }

    /// The function id: an SMC32 yielding call to the SIP owner. This phone's
    /// kernel makes its SCM calls in that form (`0x42000d07` in the trace), and
    /// another A650 authenticated its ZAP with `0x420002xx`. A yielding call can
    /// return 1, "interrupted", and is then resumed by [`Scm::call`].
    pub const fn function_id(&self) -> u32 {
        0x4200_0000 | ((SVC_PIL as u32) << 8) | self.command as u32
    }
}

/// The secure world, and the copy of the image into the reserved region.
pub trait Scm {
    /// Make one call and resume it while it is interrupted; 0 is success.
    fn call(&mut self, call: &PasCall) -> i32;
    /// Copy the loadable segments to `base` and zero the rest of `size`.
    fn load_segments(&mut self, base: u64, size: u32) -> bool;
}

/// The ZAP image as the caller prepared it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZapImage {
    /// Physical address of the MDT metadata buffer.
    pub metadata_phys: u64,
    /// Bytes the segments occupy.
    pub load_size: u32,
    /// Whether `MEM_SETUP` is needed. Read from the image; not assumed.
    pub relocatable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasError {
    /// The image description is unusable; nothing was called.
    Image,
    /// Copying the segments failed; authentication was not requested.
    Load,
    /// The secure world returned this. Final.
    Refused(i32),
}

/// Remembers a refusal for as long as the caller keeps it, so that no later
/// attempt reaches the secure world.
#[derive(Debug, Default)]
pub struct PasGate {
    refused: Option<i32>,
}

impl PasGate {
    pub const fn new() -> Self {
        PasGate { refused: None }
    }

    pub const fn refused(&self) -> Option<i32> {
        self.refused
    }

    /// INIT_IMAGE, MEM_SETUP if relocatable, load, AUTH_AND_RESET.
    pub fn authenticate(&mut self, scm: &mut impl Scm, image: &ZapImage) -> Result<(), PasError> {
        if let Some(code) = self.refused {
            return Err(PasError::Refused(code));
        }
        let (base, room) = ZAP_REGION;
        if image.metadata_phys == 0
            || image.metadata_phys & 3 != 0
            || image.load_size == 0
            || image.load_size > room
        {
            return Err(PasError::Image);
        }
        self.call(scm, CMD_INIT_IMAGE, [PAS_ID_ZAP, image.metadata_phys, 0], 2)?;
        if image.relocatable {
            let args = [PAS_ID_ZAP, base, u64::from(image.load_size)];
            self.call(scm, CMD_MEM_SETUP, args, 3)?;
        }
        if !scm.load_segments(base, image.load_size) {
            return Err(PasError::Load);
        }
        self.call(scm, CMD_AUTH_AND_RESET, [PAS_ID_ZAP, 0, 0], 1)
    }

    fn call(
        &mut self,
        scm: &mut impl Scm,
        command: u8,
        args: [u64; 3],
        count: usize,
    ) -> Result<(), PasError> {
        match scm.call(&PasCall {
            command,
            args,
            count,
        }) {
            0 => Ok(()),
            code => {
                self.refused = Some(code);
                Err(PasError::Refused(code))
            }
        }
    }
}
