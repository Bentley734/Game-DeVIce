/* Original cartridge for testing controller, video, audio and battery integration. */
.arm
.section .text
.global _start
_start:
    b start
    .space 156                     @ No logo is needed for mGBA's simulated BIOS.
    .ascii "DIGAMMA GBA "
    .ascii "Z2TE01"
    .byte 0x96
    .space 10
    .byte 0xd1                    @ Complement checksum for the cartridge header.
    .space 2
start:
    ldr r0, =0x04000000
    mov r1, #0                    @ Mode 0 with only the backdrop visible.
    strh r1, [r0]
    mov r1, #0x80                 @ Enable the audio hardware.
    strh r1, [r0, #0x84]
    ldr r1, =0x1177               @ Route pulse channel 1 to both outputs.
    strh r1, [r0, #0x80]
    mov r1, #2                    @ Select the 100% PSG ratio.
    strh r1, [r0, #0x82]
    ldr r1, =0xf080               @ Set full volume, constant envelope and 50% duty.
    strh r1, [r0, #0x62]
    ldr r1, =0x8700               @ Trigger the pulse.
    strh r1, [r0, #0x64]
    ldr r0, =0x04000130           @ Active-low keypad input.
    ldr r1, =0x0e000000           @ Battery-backed SRAM.
    ldr r2, =0x05000000           @ Background palette entry 0.
loop:
    ldrh r3, [r0]
    ldrb r4, [r1]
    mov r5, #0x001f              @ Red when idle with empty SRAM.
    cmp r4, #0x3a
    moveq r5, #0x7c00            @ Blue when data survives reload.
    tst r3, #0x01
    bne shoulders
    mov r4, #0x3a                @ A writes a value to SRAM.
    strb r4, [r1]
shoulders:
    tst r3, #0x02
    ldreq r5, =0x7c1f            @ B produces magenta.
    tst r3, #0x04
    moveq r5, #0x7c00            @ Select produces blue without writing SRAM.
    tst r3, #0x10
    ldreq r5, =0x7fe0            @ Right produces cyan.
    tst r3, #0x08
    ldreq r5, =0x03ff            @ Start produces yellow.
    tst r3, #0x100
    moveq r5, #0x03e0            @ R produces green.
    tst r3, #0x200
    ldreq r5, =0x7fff            @ L produces white.
    strh r5, [r2]
    b loop
    .ltorg
    .org 1024
