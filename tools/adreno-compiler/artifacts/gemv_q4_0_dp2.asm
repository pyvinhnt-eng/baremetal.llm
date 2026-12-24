  0[46d000c0_200600c0] shl.b r48.x, r48.x, 6
  1[20244003_0000000a] mov.f32f32 r0.w, c2.z
  2[204cc004_00000000] mov.u32u32 r1.x, 0
  3[42181800_000000c0] (ss)(nop3) add.u r0.x, r48.x, r0.x
  4[429808f8_100c0000] (nop3) cmps.u.lt p0.x, r0.x, c3.x
  5[00000200_00000000] (rpt2)nop
  6[00900000_00000047] br !p0.x, #l77
  7[42100000_0000100b] add.u r0.x, c2.w, r0.x
  8[204cc005_00000000] mov.u32u32 r1.y, 0
  9[204cc006_00000000] mov.u32u32 r1.z, 0
 10[00000200_00000000] l10:
 10[00000200_00000000] (rpt2)nop
 11[200cc0c3_00000005] mov.u32u32 r48.w, r1.y
 12[429350c8_100a00c3] (ss)cmps.u.ge hr50.x, r48.w, c2.z
 13[42ad18f8_200000c8] (ss)(nop3) cmps.s.ne p0.x, hr50.x, h(0)
 14[00000200_00000000] (rpt2)nop
 15[00800000_0000003a] br p0.x, #l73
 16[46d000c3_200300c3] shl.b r48.w, r48.w, 3
 17[46500007_100a0000] mull.u r1.w, r0.x, c2.z
 18[202cc008_00000002] mov.u32u32 r2.x, c0.z
 19[61818007_00070000] madsh.m16 r1.w, r0.x, r0.w, r1.w
 20[202cc009_00000003] mov.u32u32 r2.y, c0.w
 21[61800007_0007100a] madsh.m16 r1.w, c2.z, r0.x, r1.w
 22[202cc00b_00000006] mov.u32u32 r2.w, c1.z
 23[202cc00c_00000007] mov.u32u32 r3.x, c1.w
 24[42101016_200400c3] (ss)add.u r5.z, r48.w, 4
 25[42100007_00050007] add.u r1.w, r1.w, r1.y
 26[202cc00d_00000004] mov.u32u32 r3.y, c1.x
 27[202cc00e_00000005] mov.u32u32 r3.z, c1.y
 28[202cc00f_00000000] mov.u32u32 r3.w, c0.x
 29[202cc010_00000001] mov.u32u32 r4.x, c0.y
 30[42100011_20010005] add.u r4.y, r1.y, 1
 31[204cc00a_0f0f0f0f] mov.u32u32 r2.z, 0xf0f0f0f
 32[c0060012_04c2200f] ldg.a.u32 r4.z, g[r2.x+(r1.w<<4)], 4
 33[c0060017_04c2f00b] ldg.a.u32 r5.w, g[r2.w+(r1.y<<5)], 4
 34[5390001b_10100012] (sy)and.b r6.w, r4.z, c4.x
 35[200cc002_00000017] mov.u32u32 r0.z, r5.w
 36[4390001c_10100013] and.b r7.x, r4.w, c4.x
 37[64090412_000a3004] shrm r4.z, 4, r4.z, r2.z
 38[668d801f_00046017] dp2acc.mixed.low r7.w, r5.w, r6.w, r1.x
 39[64098413_000ab004] (nop2) shrm r4.w, 4, r4.w, r2.z
 40[668d8017_401f6002] dp2acc.mixed.high r5.w, r0.z, r6.w, r7.w
 41[4390001f_10100014] and.b r7.w, r5.x, c4.x
 42[640a0414_000a3004] shrm r5.x, 4, r5.x, r2.z
 43[640a840a_000a3004] shrm r2.z, 4, r5.y, r2.z
 44[668e0017_00176018] dp2acc.mixed.low r5.w, r6.x, r7.x, r5.w
 45[43980015_10100015] (nop2) and.b r5.y, r5.y, c4.x
 46[668e0018_40176018] dp2acc.mixed.high r6.x, r6.x, r7.x, r5.w
 47[c006001b_04c2c02d] ldg.a.u32 r6.w, g[r2.w+(r5.z<<2)], 4
 48[c0060001_02c3500b] ldg.a.u32 r0.y, g[r3.y+(r1.y<<3)], 2
 49[00001000_00000000] (ss)nop
 50[c0060005_01c3c00f] ldg.a.u32 r1.y, g[r3.w+(r1.w<<2)], 1
 51[00000100_00000000] (rpt1)nop
 52[668f8818_0018e019] (nop3) dp2acc.mixed.low r6.x, r6.y, r7.w, r6.x
 53[668f8819_4018e019] (nop3) dp2acc.mixed.high r6.y, r6.y, r7.w, r6.x
 54[668a8819_0019e01a] (nop3) dp2acc.mixed.low r6.y, r6.z, r5.y, r6.y
 55[668a881a_4019e01a] (nop3) dp2acc.mixed.high r6.z, r6.z, r5.y, r6.y
 56[7689001a_001a601b] (sy)dp2acc.mixed.low r6.z, r6.w, r4.z, r6.z
 57[200cc0c5_00000002] mov.u32u32 r49.y, r0.z
 58[40700805_00010005] (nop1) mul.f r1.y, r1.y, r0.y
 59[6689081b_401ae01b] (nop3) dp2acc.mixed.high r6.w, r6.w, r4.z, r6.z
 60[6689881b_001be01c] (nop3) dp2acc.mixed.low r6.w, r7.x, r4.w, r6.w
 61[6689801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r4.w, r6.w
 62[46d818c5_200300c5] (ss)(nop3) shl.b r49.y, r49.y, 3
 63[668a081c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r5.x, r7.x
 64[668a081d_401ce01d] (nop3) dp2acc.mixed.high r7.y, r7.y, r5.x, r7.x
 65[6685081d_001de01e] (nop3) dp2acc.mixed.low r7.y, r7.z, r2.z, r7.y
 66[6685081e_401de01e] (nop3) dp2acc.mixed.high r7.z, r7.z, r2.z, r7.y
 67[4258181e_00c5001e] (ss)(nop3) sub.u r7.z, r7.z, r49.y
 68[2014401e_0000001e] cov.s32f32 r7.z, r7.z
 69[00000200_00000000] (rpt2)nop
 70[63828006_0006001e] mad.f32 r1.z, r7.z, r1.y, r1.z
 71[200cc005_00000011] mov.u32u32 r1.y, r4.y
 72[01000000_ffffffc2] jump #l10
 73[202cc007_00000008] l73:
 73[202cc007_00000008] mov.u32u32 r1.w, c2.x
 74[202cc008_00000009] mov.u32u32 r2.x, c2.y
 75[00000500_00000000] (rpt5)nop
 76[c0d60f00_0180000c] stg.a.u32 g[r1.w+(r0.x<<2)], r1.z, 1
 77[0b000000_00000000] l77:
 77[0b000000_00000000] (jp)end
 78[00000000_00000000] nop
 79[00000000_00000000] nop
 80[00000000_00000000] nop
 81[00000000_00000000] nop
 82[00000000_00000000] nop
 83[00000000_00000000] nop
 84[00000000_00000000] nop
 85[00000000_00000000] nop
 86[00000000_00000000] nop
 87[00000000_00000000] nop
 88[00000000_00000000] nop
 89[00000000_00000000] nop
 90[00000000_00000000] nop
 91[00000000_00000000] nop
 92[00000000_00000000] nop
 93[00000000_00000000] nop
 94[00000000_00000000] nop
 95[00000000_00000000] nop
