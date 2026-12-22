/* QEMU virt loads an arm64 Linux Image at RAM base + text_offset = 0x40080000.
 * The image is position independent: boot code applies .rela.dyn relative
 * relocations when the runtime load address differs from this link address. */
ENTRY(_image_start)

SECTIONS
{
    . = 0x40080000;
    __image_start = .;

    .text : {
        KEEP(*(.text.boot))
        *(.text .text.*)
    }

    .rodata : ALIGN(8) {
        *(.rodata .rodata.*)
    }

    .data.rel.ro : ALIGN(8) {
        *(.data.rel.ro .data.rel.ro.*)
    }

    .data : ALIGN(8) {
        *(.data .data.*)
        *(.got .got.*)
    }

    .rela.dyn : ALIGN(8) {
        __rela_start = .;
        KEEP(*(.rela.dyn))
        __rela_end = .;
    }

    __load_end = .;

    .bss (NOLOAD) : ALIGN(16) {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(16);
        __bss_end = .;
    }

    .stacks (NOLOAD) : ALIGN(16) {
        __stacks_start = .;
        . += 0x40000 * 8;  /* 256 KiB per core; keep in sync with stack_guard::SLOT */
        __stacks_end = .;
    }

    __image_end = .;
    /* arm64 boot protocol: image_size is the effective size including
       NOBITS (.bss, .stacks), so the bootloader keeps the DTB and other
       payloads clear of memory the kernel zeroes or uses at startup. */
    __image_size = __image_end - __image_start;

    /DISCARD/ : {
        *(.comment)
        *(.note*)
        *(.eh_frame*)
        *(.interp)
        *(.hash)
        *(.gnu.hash)
        *(.dynsym)
        *(.dynstr)
        *(.dynamic)
        *(.plt)
        *(.rela.plt)
    }
}
