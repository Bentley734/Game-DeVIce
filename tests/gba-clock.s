@ A Game Boy Advance cartridge that reads the clock chip on it (S-3511A, at the ROM's GPIO port) again and again and shows the seven
@ bytes (year, month, day, weekday, hours, minutes, seconds, BCD) as the first pixels of the screen: colour = the byte.
    .syntax unified
    .arm
    .text
start:
    b main
    .org 0xa0
    .ascii "CLOCK TEST\0\0"
    .ascii "BPEE01"
    .byte 0x96
    .org 0x200
main:
    mov r0, #0x04000000
    mov r1, #0x400
    orr r1, r1, #3
    strh r1, [r0]
    mov r4, #0x08000000
again:
    mov r0, #1
    strh r0, [r4, #0xc8]
    strh r0, [r4, #0xc4]
    mov r0, #7
    strh r0, [r4, #0xc6]
    mov r0, #1
    strh r0, [r4, #0xc4]
    mov r0, #5
    strh r0, [r4, #0xc4]
    mov r1, #0x65
    mov r2, #8
send:
    mov r3, r1, lsr #7
    and r3, r3, #1
    mov r3, r3, lsl #1
    orr r3, r3, #4
    strh r3, [r4, #0xc4]
    strh r3, [r4, #0xc4]
    strh r3, [r4, #0xc4]
    orr r3, r3, #1
    strh r3, [r4, #0xc4]
    mov r1, r1, lsl #1
    subs r2, r2, #1
    bne send
    mov r0, #5
    strh r0, [r4, #0xc6]
    mov r5, #0x06000000
    mov r6, #7
byte:
    mov r1, #0
    mov r2, #8
bit:
    mov r3, #4
    strh r3, [r4, #0xc4]
    strh r3, [r4, #0xc4]
    strh r3, [r4, #0xc4]
    mov r3, #5
    strh r3, [r4, #0xc4]
    ldrh r3, [r4, #0xc4]
    mov r3, r3, lsr #1
    and r3, r3, #1
    mov r1, r1, lsr #1
    orr r1, r1, r3, lsl #7
    subs r2, r2, #1
    bne bit
    strh r1, [r5], #2
    subs r6, r6, #1
    bne byte
    mov r0, #1
    strh r0, [r4, #0xc4]
    strh r0, [r4, #0xc4]
    b again
