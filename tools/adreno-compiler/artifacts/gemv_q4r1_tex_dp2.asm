  0[46d000c0_200600c0] shl.b r48.x, r48.x, 6
  1[20244003_00000008] mov.f32f32 r0.w, c2.x
  2[204cc004_00000000] mov.u32u32 r1.x, 0
  3[42181800_000000c0] (ss)(nop3) add.u r0.x, r48.x, r0.x
  4[429808f8_100a0000] (nop3) cmps.u.lt p0.x, r0.x, c2.z
  5[00000200_00000000] (rpt2)nop
  6[00900000_00000043] br !p0.x, #l73
  7[42100000_00001009] add.u r0.x, c2.y, r0.x
  8[204cc005_00000000] mov.u32u32 r1.y, 0
  9[204cc006_00000000] mov.u32u32 r1.z, 0
 10[00000100_00000000] l10:
 10[00000100_00000000] (rpt1)nop
 11[200cc0c3_00000005] mov.u32u32 r48.w, r1.y
 12[429350c8_100800c3] (ss)cmps.u.ge hr50.x, r48.w, c2.x
 13[42ad18f8_200000c8] (ss)(nop3) cmps.s.ne p0.x, hr50.x, h(0)
 14[00000200_00000000] (rpt2)nop
 15[00800000_00000036] br p0.x, #l69
 16[46d000c3_200300c3] shl.b r48.w, r48.w, 3
 17[202cc008_00000004] mov.u32u32 r2.x, c1.x
 18[202cc009_00000005] mov.u32u32 r2.y, c1.y
 19[46500007_10080000] mull.u r1.w, r0.x, c2.x
 20[204cc016_00000000] mov.u32u32 r5.z, 0
 21[61818007_00070000] madsh.m16 r1.w, r0.x, r0.w, r1.w
 22[202cc00e_00000002] mov.u32u32 r3.z, c0.z
 23[61800007_00071008] madsh.m16 r1.w, c2.x, r0.x, r1.w
 24[42101014_200400c3] (ss)add.u r5.x, r48.w, 4
 25[c006000a_04c2300b] ldg.a.u32 r2.z, g[r2.x+(r1.y<<5)], 4
 26[202cc00f_00000003] mov.u32u32 r3.w, c0.w
 27[202cc010_00000000] mov.u32u32 r4.x, c0.x
 28[42100015_00050007] add.u r5.y, r1.w, r1.y
 29[202cc011_00000001] mov.u32u32 r4.y, c0.y
 30[204cc012_0f0f0f0f] mov.u32u32 r4.z, 0xf0f0f0f
 31[42180813_20010005] (nop3) add.u r4.w, r1.y, 1
 32[a0003f17_0000002b] isam.1d (u32)(xyzw)r5.w, r5.y, s#0, t#0
 33[53900b1b_10100017] (sy)(rpt3)and.b r6.w, (r)r5.w, c4.x
 34[668d801f_0004600a] dp2acc.mixed.low r7.w, r2.z, r6.w, r1.x
 35[640b8617_0012b004] (rpt2)shrm r5.w, 4, (r)r5.w, r4.z
 36[668d800a_401f600a] dp2acc.mixed.high r2.z, r2.z, r6.w, r7.w
 37[640d0412_0012b004] (nop2) shrm r4.z, 4, r6.z, r4.z
 38[668e080a_000ae00b] (nop3) dp2acc.mixed.low r2.z, r2.w, r7.x, r2.z
 39[668e000b_400a600b] dp2acc.mixed.high r2.w, r2.w, r7.x, r2.z
 40[c0060007_04c20029] ldg.a.u32 r1.w, g[r2.x+(r5.x<<2)], 4
 41[00000200_00000000] (rpt2)nop
 42[668e880b_000be00c] (nop3) dp2acc.mixed.low r2.w, r3.x, r7.y, r2.w
 43[668e880c_400be00c] (nop3) dp2acc.mixed.high r3.x, r3.x, r7.y, r2.w
 44[668f080c_000ce00d] (nop3) dp2acc.mixed.low r3.x, r3.y, r7.z, r3.x
 45[668f000d_400c600d] dp2acc.mixed.high r3.y, r3.y, r7.z, r3.x
 46[c006000b_02c3900b] ldg.a.u32 r2.w, g[r3.z+(r1.y<<3)], 2
 47[00001000_00000000] (ss)nop
 48[c006000e_01c4002b] ldg.a.u32 r3.z, g[r4.x+(r5.y<<2)], 1
 49[200cc005_00000013] mov.u32u32 r1.y, r4.w
 50[300cc002_00000007] (sy)mov.u32u32 r0.z, r1.w
 51[200cc0c5_0000000c] mov.u32u32 r49.y, r3.x
 52[4070080e_000b000e] (nop1) mul.f r3.z, r3.z, r2.w
 53[668b800d_000d6002] dp2acc.mixed.low r3.y, r0.z, r5.w, r3.y
 54[200cc002_00000007] mov.u32u32 r0.z, r1.w
 55[00000200_00000000] (rpt2)nop
 56[668b8007_400d6002] dp2acc.mixed.high r1.w, r0.z, r5.w, r3.y
 57[46d818c5_200300c5] (ss)(nop3) shl.b r49.y, r49.y, 3
 58[668c0807_0007e008] (nop3) dp2acc.mixed.low r1.w, r2.x, r6.x, r1.w
 59[668c0808_4007e008] (nop3) dp2acc.mixed.high r2.x, r2.x, r6.x, r1.w
 60[668c8808_0008e009] (nop3) dp2acc.mixed.low r2.x, r2.y, r6.y, r2.x
 61[668c8809_4008e009] (nop3) dp2acc.mixed.high r2.y, r2.y, r6.y, r2.x
 62[66890809_0009e00a] (nop3) dp2acc.mixed.low r2.y, r2.z, r4.z, r2.y
 63[6689080a_4009e00a] (nop3) dp2acc.mixed.high r2.z, r2.z, r4.z, r2.y
 64[4258180a_00c5000a] (ss)(nop3) sub.u r2.z, r2.z, r49.y
 65[2014400a_0000000a] cov.s32f32 r2.z, r2.z
 66[00000200_00000000] (rpt2)nop
 67[63870006_0006000a] mad.f32 r1.z, r2.z, r3.z, r1.z
 68[01000000_ffffffc6] jump #l10
 69[202cc00f_00000006] l69:
 69[202cc00f_00000006] mov.u32u32 r3.w, c1.z
 70[202cc010_00000007] mov.u32u32 r4.x, c1.w
 71[00000500_00000000] (rpt5)nop
 72[c0d61f00_0180000c] stg.a.u32 g[r3.w+(r0.x<<2)], r1.z, 1
 73[0b000000_00000000] l73:
 73[0b000000_00000000] (jp)end
 74[00000000_00000000] nop
 75[00000000_00000000] nop
 76[00000000_00000000] nop
 77[00000000_00000000] nop
 78[00000000_00000000] nop
 79[00000000_00000000] nop
