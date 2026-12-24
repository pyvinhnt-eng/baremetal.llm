  0[46d000c0_200600c0] shl.b r48.x, r48.x, 6
  1[20244003_0000000a] mov.f32f32 r0.w, c2.z
  2[204cc004_00000000] mov.u32u32 r1.x, 0
  3[42181800_000000c0] (ss)(nop3) add.u r0.x, r48.x, r0.x
  4[429808f8_100c0000] (nop3) cmps.u.lt p0.x, r0.x, c3.x
  5[00000200_00000000] (rpt2)nop
  6[00900000_00000042] br !p0.x, #l72
  7[42100000_0000100b] add.u r0.x, c2.w, r0.x
  8[204cc005_00000000] mov.u32u32 r1.y, 0
  9[204cc006_00000000] mov.u32u32 r1.z, 0
 10[00000100_00000000] l10:
 10[00000100_00000000] (rpt1)nop
 11[200cc0c3_00000005] mov.u32u32 r48.w, r1.y
 12[429350c8_100a00c3] (ss)cmps.u.ge hr50.x, r48.w, c2.z
 13[42ad18f8_200000c8] (ss)(nop3) cmps.s.ne p0.x, hr50.x, h(0)
 14[00000200_00000000] (rpt2)nop
 15[00800000_00000035] br p0.x, #l68
 16[46d000c3_200300c3] shl.b r48.w, r48.w, 3
 17[46500007_100a0000] mull.u r1.w, r0.x, c2.z
 18[202cc008_00000002] mov.u32u32 r2.x, c0.z
 19[61818007_00070000] madsh.m16 r1.w, r0.x, r0.w, r1.w
 20[202cc009_00000003] mov.u32u32 r2.y, c0.w
 21[61800007_0007100a] madsh.m16 r1.w, c2.z, r0.x, r1.w
 22[202cc00a_00000006] mov.u32u32 r2.z, c1.z
 23[202cc00b_00000007] mov.u32u32 r2.w, c1.w
 24[202cc00c_00000004] mov.u32u32 r3.x, c1.x
 25[42100007_00050007] add.u r1.w, r1.w, r1.y
 26[202cc00d_00000005] mov.u32u32 r3.y, c1.y
 27[202cc00e_00000000] mov.u32u32 r3.z, c0.x
 28[202cc00f_00000001] mov.u32u32 r3.w, c0.y
 29[46d00016_20030007] shl.b r5.z, r1.w, 3
 30[42101015_200400c3] (ss)add.u r5.y, r48.w, 4
 31[42100010_20010005] add.u r4.x, r1.y, 1
 32[c0060011_04c2300f] ldg.a.u32 r4.y, g[r2.x+(r1.w<<5)], 4
 33[00000000_00000000] nop
 34[42180816_20040016] (nop3) add.u r5.z, r5.z, 4
 35[00000200_00000000] (rpt2)nop
 36[c0060017_04c2002d] ldg.a.u32 r5.w, g[r2.x+(r5.z<<2)], 4
 37[c006001b_04c2b00b] ldg.a.u32 r6.w, g[r2.z+(r1.y<<5)], 4
 38[00001000_00000000] (ss)nop
 39[c0060008_04c2802b] ldg.a.u32 r2.x, g[r2.z+(r5.y<<2)], 4
 40[c006000c_02c3100b] ldg.a.u32 r3.x, g[r3.x+(r1.y<<3)], 2
 41[c006000e_01c3800f] ldg.a.u32 r3.z, g[r3.z+(r1.w<<2)], 1
 42[200cd005_00000010] (ss)mov.u32u32 r1.y, r4.x
 43[300cc002_0000001b] (sy)mov.u32u32 r0.z, r6.w
 44[200cc0c5_0000000d] mov.u32u32 r49.y, r3.y
 45[6688800f_0004601b] dp2acc.mixed.low r3.w, r6.w, r4.y, r1.x
 46[4078000e_000c000e] (nop2) mul.f r3.z, r3.z, r3.x
 47[6688881b_400fe002] (nop3) dp2acc.mixed.high r6.w, r0.z, r4.y, r3.w
 48[6689001b_001b601c] dp2acc.mixed.low r6.w, r7.x, r4.z, r6.w
 49[46d818c5_200700c5] (ss)(nop3) shl.b r49.y, r49.y, 7
 50[6689081c_401be01c] (nop3) dp2acc.mixed.high r7.x, r7.x, r4.z, r6.w
 51[6689881c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r4.w, r7.x
 52[6689881d_401ce01d] (nop3) dp2acc.mixed.high r7.y, r7.y, r4.w, r7.x
 53[668a081d_001de01e] (nop3) dp2acc.mixed.low r7.y, r7.z, r5.x, r7.y
 54[668a081e_401de01e] (nop3) dp2acc.mixed.high r7.z, r7.z, r5.x, r7.y
 55[668b881e_001ee008] (nop3) dp2acc.mixed.low r7.z, r2.x, r5.w, r7.z
 56[668b8808_401ee008] (nop3) dp2acc.mixed.high r2.x, r2.x, r5.w, r7.z
 57[668c0808_0008e009] (nop3) dp2acc.mixed.low r2.x, r2.y, r6.x, r2.x
 58[668c0809_4008e009] (nop3) dp2acc.mixed.high r2.y, r2.y, r6.x, r2.x
 59[668c8809_0009e00a] (nop3) dp2acc.mixed.low r2.y, r2.z, r6.y, r2.y
 60[668c880a_4009e00a] (nop3) dp2acc.mixed.high r2.z, r2.z, r6.y, r2.y
 61[668d080a_000ae00b] (nop3) dp2acc.mixed.low r2.z, r2.w, r6.z, r2.z
 62[668d080b_400ae00b] (nop3) dp2acc.mixed.high r2.w, r2.w, r6.z, r2.z
 63[4258180b_00c5000b] (ss)(nop3) sub.u r2.w, r2.w, r49.y
 64[2014400b_0000000b] cov.s32f32 r2.w, r2.w
 65[00000200_00000000] (rpt2)nop
 66[63870006_0006000b] mad.f32 r1.z, r2.w, r3.z, r1.z
 67[01000000_ffffffc7] jump #l10
 68[202cc010_00000008] l68:
 68[202cc010_00000008] mov.u32u32 r4.x, c2.x
 69[202cc011_00000009] mov.u32u32 r4.y, c2.y
 70[00000500_00000000] (rpt5)nop
 71[c0d62100_0180000c] stg.a.u32 g[r4.x+(r0.x<<2)], r1.z, 1
 72[0b000000_00000000] l72:
 72[0b000000_00000000] (jp)end
 73[00000000_00000000] nop
 74[00000000_00000000] nop
 75[00000000_00000000] nop
 76[00000000_00000000] nop
 77[00000000_00000000] nop
 78[00000000_00000000] nop
 79[00000000_00000000] nop
