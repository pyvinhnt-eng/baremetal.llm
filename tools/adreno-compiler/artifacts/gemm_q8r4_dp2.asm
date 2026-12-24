  0[03820000_00000008] shps #l8
  1[02820000_00000007] getone #l8
  2[421000c3_27ff100d] add.u r48.w, c3.y, -1
  3[46f000c4_2002100b] shr.b r49.x, c2.w, 2
  4[00001000_00000000] (ss)nop
  5[c7060010_01800186] stc.u32 c[16], r48.w, 1
  6[c7060011_01800188] stc.u32 c[17], r49.x, 1
  7[14021000_00000000] (sy)(ss)shpe
  8[4ed000c0_200600c0] l8:
  8[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  9[46d000c1_200100c1] shl.b r48.y, r48.y, 1
 10[429340ca_100d00c1] cmps.u.ge hr50.z, r48.y, c3.y
 11[20244003_0000000a] mov.f32f32 r0.w, c2.z
 12[204cc004_00000000] mov.u32u32 r1.x, 0
 13[42101000_000000c0] (ss)add.u r0.x, r48.x, r0.x
 14[42ad00fa_200000ca] (nop2) cmps.s.ne p0.z, hr50.z, h(0)
 15[46d80805_20020000] (nop3) shl.b r1.y, r0.x, 2
 16[429b08f9_100c0005] (nop3) cmps.u.ge p0.y, r1.y, c3.x
 17[00000200_00000000] (rpt2)nop
 18[00c04020_000001be] brao p0.z, p0.y, #l464
 19[421000c6_200100c1] add.u r49.z, r48.y, 1
 20[204cc0c8_00000000] mov.u32u32 r50.x, 0
 21[42d000c7_101000c6] min.u r49.w, r49.z, c4.x
 22[42100000_00001011] add.u r0.x, c4.y, r0.x
 23[204cc006_00000000] mov.u32u32 r1.z, 0
 24[204cc00d_00000000] mov.u32u32 r3.y, 0
 25[204cc00c_00000000] mov.u32u32 r3.x, 0
 26[204cc00b_00000000] mov.u32u32 r2.w, 0
 27[204cc00a_00000000] mov.u32u32 r2.z, 0
 28[204cc009_00000000] mov.u32u32 r2.y, 0
 29[204cc008_00000000] mov.u32u32 r2.x, 0
 30[204cc007_00000000] mov.u32u32 r1.w, 0
 31[429340d2_100a00c8] l31:
 31[429340d2_100a00c8] cmps.u.ge hr52.z, r50.x, c2.z
 32[42ad18f9_200000d2] (ss)(nop3) cmps.s.ne p0.y, hr52.z, h(0)
 33[00000200_00000000] (rpt2)nop
 34[00a00000_000000fc] br p0.y, #l286
 35[46f000ca_2010100a] shr.b r50.z, c2.z, 16
 36[465000cb_100a00c1] mull.u r50.w, r48.y, c2.z
 37[46f000cc_201000c1] shr.b r51.x, r48.y, 16
 38[465000ca_00ca00c1] mull.u r50.z, r48.y, r50.z
 39[465000cc_00cc100a] mull.u r51.x, c2.z, r51.x
 40[46d000ca_201000ca] shl.b r50.z, r50.z, 16
 41[46d000cc_201000cc] shl.b r51.x, r51.x, 16
 42[421000ca_00cb00ca] add.u r50.z, r50.z, r50.w
 43[421000cc_00ca00cc] add.u r51.x, r51.x, r50.z
 44[421000cc_00c800cc] add.u r51.x, r51.x, r50.x
 45[46f000cd_2010100a] shr.b r51.y, c2.z, 16
 46[465000ce_100a00c7] mull.u r51.z, r49.w, c2.z
 47[46f000cf_201000c7] shr.b r51.w, r49.w, 16
 48[465000cd_00cd00c7] mull.u r51.y, r49.w, r51.y
 49[465000cf_00cf100a] mull.u r51.w, c2.z, r51.w
 50[46d000cd_201000cd] shl.b r51.y, r51.y, 16
 51[46d000cf_201000cf] shl.b r51.w, r51.w, 16
 52[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
 53[421000cf_00cd00cf] add.u r51.w, r51.w, r51.y
 54[421000cf_00c800cf] add.u r51.w, r51.w, r50.x
 55[46d000d0_200300cf] shl.b r52.x, r51.w, 3
 56[4650000e_100a0000] mull.u r3.z, r0.x, c2.z
 57[202cc00f_00000006] mov.u32u32 r3.w, c1.z
 58[6181800e_000e0000] madsh.m16 r3.z, r0.x, r0.w, r3.z
 59[202cc010_00000007] mov.u32u32 r4.x, c1.w
 60[6180000e_000e100a] madsh.m16 r3.z, c2.z, r0.x, r3.z
 61[202cc011_00000004] mov.u32u32 r4.y, c1.x
 62[200cd01f_000000cc] (ss)mov.u32u32 r7.w, r51.x
 63[46d000cc_200300cc] shl.b r51.x, r51.x, 3
 64[202cc012_00000005] mov.u32u32 r4.z, c1.y
 65[4210000e_00c8000e] add.u r3.z, r3.z, r50.x
 66[421000c8_200100c8] add.u r50.x, r50.x, 1
 67[202cc013_00000000] mov.u32u32 r4.w, c0.x
 68[202cc014_00000001] mov.u32u32 r5.x, c0.y
 69[202cc015_00000002] mov.u32u32 r5.y, c0.z
 70[202cc016_00000003] mov.u32u32 r5.z, c0.w
 71[c0060020_04c3f03f] ldg.a.u32 r8.x, g[r3.w+(r7.w<<5)], 4
 72[200cc025_000000cf] mov.u32u32 r9.y, r51.w
 73[42100026_200400d0] add.u r9.z, r52.x, 4
 74[42101024_200400cc] (ss)add.u r9.x, r51.x, 4
 75[46d80817_2005000e] (nop3) shl.b r5.w, r3.z, 5
 76[42100018_20100017] add.u r6.x, r5.w, 16
 77[42100019_20040017] add.u r6.y, r5.w, 4
 78[c0060027_04c3c049] ldg.a.u32 r9.w, g[r3.w+(r9.x<<2)], 4
 79[c006002b_02c4503f] ldg.a.u32 r10.w, g[r4.y+(r7.w<<3)], 2
 80[c006002d_04c3f04b] ldg.a.u32 r11.y, g[r3.w+(r9.y<<5)], 4
 81[c0060031_04c3c04d] ldg.a.u32 r12.y, g[r3.w+(r9.z<<2)], 4
 82[c0060035_02c4504b] ldg.a.u32 r13.y, g[r4.y+(r9.y<<3)], 2
 83[c0060037_04c4e01d] ldg.a.u32 r13.w, g[r4.w+(r3.z<<4)], 4
 84[4210001a_20140017] add.u r6.z, r5.w, 20
 85[c006003b_04c5402f] ldg.a.u32 r14.w, g[r5.y+(r5.w<<2)], 4
 86[4210001b_20080017] add.u r6.w, r5.w, 8
 87[4210001c_20180017] add.u r7.x, r5.w, 24
 88[4210001d_200c0017] add.u r7.y, r5.w, 12
 89[4210001e_201c0017] add.u r7.z, r5.w, 28
 90[00001000_00000000] (ss)nop
 91[c006000e_04c54031] ldg.a.u32 r3.z, g[r5.y+(r6.x<<2)], 4
 92[769d8012_00046020] (sy)dp2acc.mixed.low r4.z, r8.x, r14.w, r1.x
 93[200cc0d2_00000036] mov.u32u32 r52.z, r13.z
 94[200cc0d1_0000002c] mov.u32u32 r52.y, r11.x
 95[669d8014_0004602d] dp2acc.mixed.low r5.x, r11.y, r14.w, r1.x
 96[669d8012_40126020] dp2acc.mixed.high r4.z, r8.x, r14.w, r4.z
 97[200cc002_00000027] mov.u32u32 r0.z, r9.w
 98[40700013_002b0037] mul.f r4.w, r13.w, r10.w
 99[669d803b_4014602d] dp2acc.mixed.high r14.w, r11.y, r14.w, r5.x
100[669e0012_00126021] dp2acc.mixed.low r4.z, r8.y, r15.x, r4.z
101[46d010d2_200700d2] (ss)shl.b r52.z, r52.z, 7
102[46d000d1_200700d1] shl.b r52.y, r52.y, 7
103[40700037_00350037] mul.f r13.w, r13.w, r13.y
104[40700014_002b0038] mul.f r5.x, r14.x, r10.w
105[669e003b_003b602e] dp2acc.mixed.low r14.w, r11.z, r15.x, r14.w
106[669e0012_40126021] dp2acc.mixed.high r4.z, r8.y, r15.x, r4.z
107[40700838_00350038] (nop1) mul.f r14.x, r14.x, r13.y
108[669e003c_403b602e] dp2acc.mixed.high r15.x, r11.z, r15.x, r14.w
109[669e8012_0012e022] (nop2) dp2acc.mixed.low r4.z, r8.z, r15.y, r4.z
110[669e803c_003c602f] dp2acc.mixed.low r15.x, r11.w, r15.y, r15.x
111[669e8012_4012e022] (nop2) dp2acc.mixed.high r4.z, r8.z, r15.y, r4.z
112[669e803d_403c602f] dp2acc.mixed.high r15.y, r11.w, r15.y, r15.x
113[669f0012_0012e023] (nop2) dp2acc.mixed.low r4.z, r8.w, r15.z, r4.z
114[669f003d_003d6030] dp2acc.mixed.low r15.y, r12.x, r15.z, r15.y
115[669f0012_4012e023] (nop2) dp2acc.mixed.high r4.z, r8.w, r15.z, r4.z
116[669f003e_403d6030] dp2acc.mixed.high r15.z, r12.x, r15.z, r15.y
117[66870012_0012e027] (nop2) dp2acc.mixed.low r4.z, r9.w, r3.z, r4.z
118[6687003e_003e6031] dp2acc.mixed.low r15.z, r12.y, r3.z, r15.z
119[66870012_4012e027] (nop2) dp2acc.mixed.high r4.z, r9.w, r3.z, r4.z
120[6687000e_403e6031] dp2acc.mixed.high r3.z, r12.y, r3.z, r15.z
121[c006003b_04c54033] ldg.a.u32 r14.w, g[r5.y+(r6.y<<2)], 4
122[00001000_00000000] (ss)nop
123[c0060017_04c54035] ldg.a.u32 r5.w, g[r5.y+(r6.z<<2)], 4
124[66878812_00126028] (nop1) dp2acc.mixed.low r4.z, r10.x, r3.w, r4.z
125[6687880e_000e6032] (nop1) dp2acc.mixed.low r3.z, r12.z, r3.w, r3.z
126[66878812_40126028] (nop1) dp2acc.mixed.high r4.z, r10.x, r3.w, r4.z
127[6687880f_400e6032] (nop1) dp2acc.mixed.high r3.w, r12.z, r3.w, r3.z
128[66880812_00126029] (nop1) dp2acc.mixed.low r4.z, r10.y, r4.x, r4.z
129[6688080f_000f6033] (nop1) dp2acc.mixed.low r3.w, r12.w, r4.x, r3.w
130[66880812_40126029] (nop1) dp2acc.mixed.high r4.z, r10.y, r4.x, r4.z
131[66880810_400f6033] (nop1) dp2acc.mixed.high r4.x, r12.w, r4.x, r3.w
132[66888812_0012602a] (nop1) dp2acc.mixed.low r4.z, r10.z, r4.y, r4.z
133[66888810_00106034] (nop1) dp2acc.mixed.low r4.x, r13.x, r4.y, r4.x
134[66888812_4012602a] (nop1) dp2acc.mixed.high r4.z, r10.z, r4.y, r4.z
135[66888011_40106034] dp2acc.mixed.high r4.y, r13.x, r4.y, r4.x
136[40700010_002b0039] mul.f r4.x, r14.y, r10.w
137[40700039_00350039] mul.f r14.y, r14.y, r13.y
138[42500012_00d10012] sub.u r4.z, r4.z, r52.y
139[42580011_00d20011] (nop2) sub.u r4.y, r4.y, r52.z
140[20144012_00000012] cov.s32f32 r4.z, r4.z
141[20144011_00000011] cov.s32f32 r4.y, r4.y
142[00000100_00000000] (rpt1)nop
143[6389800d_000d0012] mad.f32 r3.y, r4.z, r4.w, r3.y
144[639b800c_000c0011] mad.f32 r3.x, r4.y, r13.w, r3.x
145[40700011_002b003a] mul.f r4.y, r14.z, r10.w
146[4070003a_0035003a] mul.f r14.z, r14.z, r13.y
147[769d801f_00046020] (sy)dp2acc.mixed.low r7.w, r8.x, r14.w, r1.x
148[669d8024_0004e02d] (nop2) dp2acc.mixed.low r9.x, r11.y, r14.w, r1.x
149[669d801f_401f6020] dp2acc.mixed.high r7.w, r8.x, r14.w, r7.w
150[669d803b_4024e02d] (nop2) dp2acc.mixed.high r14.w, r11.y, r14.w, r9.x
151[669e001f_001f6021] dp2acc.mixed.low r7.w, r8.y, r15.x, r7.w
152[669e003b_003be02e] (nop2) dp2acc.mixed.low r14.w, r11.z, r15.x, r14.w
153[669e001f_401f6021] dp2acc.mixed.high r7.w, r8.y, r15.x, r7.w
154[669e003c_403be02e] (nop2) dp2acc.mixed.high r15.x, r11.z, r15.x, r14.w
155[669e801f_001f6022] dp2acc.mixed.low r7.w, r8.z, r15.y, r7.w
156[669e803c_003ce02f] (nop2) dp2acc.mixed.low r15.x, r11.w, r15.y, r15.x
157[669e801f_401f6022] dp2acc.mixed.high r7.w, r8.z, r15.y, r7.w
158[669e803d_403ce02f] (nop2) dp2acc.mixed.high r15.y, r11.w, r15.y, r15.x
159[669f001f_001f6023] dp2acc.mixed.low r7.w, r8.w, r15.z, r7.w
160[669f003d_003de030] (nop2) dp2acc.mixed.low r15.y, r12.x, r15.z, r15.y
161[669f001f_401f6023] dp2acc.mixed.high r7.w, r8.w, r15.z, r7.w
162[669f003e_403de030] (nop2) dp2acc.mixed.high r15.z, r12.x, r15.z, r15.y
163[668b801f_001f6002] dp2acc.mixed.low r7.w, r0.z, r5.w, r7.w
164[668b803e_003e6031] dp2acc.mixed.low r15.z, r12.y, r5.w, r15.z
165[200cc002_00000027] mov.u32u32 r0.z, r9.w
166[00000200_00000000] (rpt2)nop
167[668b801f_401f6002] dp2acc.mixed.high r7.w, r0.z, r5.w, r7.w
168[668b8017_403e6031] dp2acc.mixed.high r5.w, r12.y, r5.w, r15.z
169[200cc002_00000029] mov.u32u32 r0.z, r10.y
170[00000000_00000000] nop
171[668c001f_001f6028] dp2acc.mixed.low r7.w, r10.x, r6.x, r7.w
172[668c0017_0017e032] (nop2) dp2acc.mixed.low r5.w, r12.z, r6.x, r5.w
173[668c001f_401f6028] dp2acc.mixed.high r7.w, r10.x, r6.x, r7.w
174[668c0018_4017e032] (nop2) dp2acc.mixed.high r6.x, r12.z, r6.x, r5.w
175[668c801f_001f6002] dp2acc.mixed.low r7.w, r0.z, r6.y, r7.w
176[668c8018_00186033] dp2acc.mixed.low r6.x, r12.w, r6.y, r6.x
177[200cc002_00000029] mov.u32u32 r0.z, r10.y
178[00000200_00000000] (rpt2)nop
179[668c801f_401f6002] dp2acc.mixed.high r7.w, r0.z, r6.y, r7.w
180[668c8019_40186033] dp2acc.mixed.high r6.y, r12.w, r6.y, r6.x
181[200cc002_00000027] mov.u32u32 r0.z, r9.w
182[00000000_00000000] nop
183[668d001f_001f602a] dp2acc.mixed.low r7.w, r10.z, r6.z, r7.w
184[668d0019_0019e034] (nop2) dp2acc.mixed.low r6.y, r13.x, r6.z, r6.y
185[668d001f_401f602a] dp2acc.mixed.high r7.w, r10.z, r6.z, r7.w
186[668d001a_4019e034] (nop2) dp2acc.mixed.high r6.z, r13.x, r6.z, r6.y
187[4250001f_00d1001f] sub.u r7.w, r7.w, r52.y
188[4258001a_00d2001a] (nop2) sub.u r6.z, r6.z, r52.z
189[2014401f_0000001f] cov.s32f32 r7.w, r7.w
190[2014401a_0000001a] cov.s32f32 r6.z, r6.z
191[00000100_00000000] (rpt1)nop
192[638a000b_000b001f] mad.f32 r2.w, r7.w, r5.x, r2.w
193[639c000a_000a001a] mad.f32 r2.z, r6.z, r14.x, r2.z
194[c0060035_04c54037] ldg.a.u32 r13.y, g[r5.y+(r6.w<<2)], 4
195[c006003b_04c54039] ldg.a.u32 r14.w, g[r5.y+(r7.x<<2)], 4
196[c0060017_04c5403b] ldg.a.u32 r5.w, g[r5.y+(r7.y<<2)], 4
197[00001000_00000000] (ss)nop
198[c006001b_04c5403d] ldg.a.u32 r6.w, g[r5.y+(r7.z<<2)], 4
199[769a803f_00046020] (sy)dp2acc.mixed.low r15.w, r8.x, r13.y, r1.x
200[668b801f_00046020] dp2acc.mixed.low r7.w, r8.x, r5.w, r1.x
201[669a8801_0004602d] (nop1) dp2acc.mixed.low r0.y, r11.y, r13.y, r1.x
202[669a803f_403f6020] dp2acc.mixed.high r15.w, r8.x, r13.y, r15.w
203[668b8020_401fe020] (nop2) dp2acc.mixed.high r8.x, r8.x, r5.w, r7.w
204[669b003f_003f6021] dp2acc.mixed.low r15.w, r8.y, r13.z, r15.w
205[668c0020_0020e021] (nop2) dp2acc.mixed.low r8.x, r8.y, r6.x, r8.x
206[669b003f_403f6021] dp2acc.mixed.high r15.w, r8.y, r13.z, r15.w
207[668c0021_40206021] dp2acc.mixed.high r8.y, r8.y, r6.x, r8.x
208[668b8820_0004602d] (nop1) dp2acc.mixed.low r8.x, r11.y, r5.w, r1.x
209[669b803f_003f6022] dp2acc.mixed.low r15.w, r8.z, r13.w, r15.w
210[668c8021_0021e022] (nop2) dp2acc.mixed.low r8.y, r8.z, r6.y, r8.y
211[669b803f_403f6022] dp2acc.mixed.high r15.w, r8.z, r13.w, r15.w
212[668c8022_4021e022] (nop2) dp2acc.mixed.high r8.z, r8.z, r6.y, r8.y
213[669c003f_003f6023] dp2acc.mixed.low r15.w, r8.w, r14.x, r15.w
214[668d0022_0022e023] (nop2) dp2acc.mixed.low r8.z, r8.w, r6.z, r8.z
215[669c003f_403f6023] dp2acc.mixed.high r15.w, r8.w, r14.x, r15.w
216[668d0023_4022e023] (nop2) dp2acc.mixed.high r8.w, r8.w, r6.z, r8.z
217[669d803f_003f6002] dp2acc.mixed.low r15.w, r0.z, r14.w, r15.w
218[200cc002_00000027] mov.u32u32 r0.z, r9.w
219[00000200_00000000] (rpt2)nop
220[669d803f_403f6002] dp2acc.mixed.high r15.w, r0.z, r14.w, r15.w
221[200cc002_00000029] mov.u32u32 r0.z, r10.y
222[00000100_00000000] (rpt1)nop
223[669e083f_003fe028] (nop3) dp2acc.mixed.low r15.w, r10.x, r15.x, r15.w
224[669e083f_403fe028] (nop3) dp2acc.mixed.high r15.w, r10.x, r15.x, r15.w
225[669e803f_003f6002] dp2acc.mixed.low r15.w, r0.z, r15.y, r15.w
226[200cc002_00000029] mov.u32u32 r0.z, r10.y
227[00000200_00000000] (rpt2)nop
228[669e803f_403f6002] dp2acc.mixed.high r15.w, r0.z, r15.y, r15.w
229[200cc002_0000002d] mov.u32u32 r0.z, r11.y
230[668b882d_4020602d] (nop1) dp2acc.mixed.high r11.y, r11.y, r5.w, r8.x
231[669f003f_003f602a] dp2acc.mixed.low r15.w, r10.z, r15.z, r15.w
232[669a8035_40016002] dp2acc.mixed.high r13.y, r0.z, r13.y, r0.y
233[668c002d_002d602e] dp2acc.mixed.low r11.y, r11.z, r6.x, r11.y
234[200cc002_00000027] mov.u32u32 r0.z, r9.w
235[669f003f_403f602a] dp2acc.mixed.high r15.w, r10.z, r15.z, r15.w
236[669b0835_0035602e] (nop1) dp2acc.mixed.low r13.y, r11.z, r13.z, r13.y
237[668d8023_00236002] dp2acc.mixed.low r8.w, r0.z, r6.w, r8.w
238[200cc002_00000027] mov.u32u32 r0.z, r9.w
239[669b0036_4035602e] dp2acc.mixed.high r13.z, r11.z, r13.z, r13.y
240[668c002e_402d602e] dp2acc.mixed.high r11.z, r11.z, r6.x, r11.y
241[4250003f_00d1003f] sub.u r15.w, r15.w, r52.y
242[668d8027_40236002] dp2acc.mixed.high r9.w, r0.z, r6.w, r8.w
243[669b8036_0036602f] dp2acc.mixed.low r13.z, r11.w, r13.w, r13.z
244[668c802e_002e602f] dp2acc.mixed.low r11.z, r11.w, r6.y, r11.z
245[2014403f_0000003f] cov.s32f32 r15.w, r15.w
246[668e0027_00276028] dp2acc.mixed.low r9.w, r10.x, r7.x, r9.w
247[669b8037_4036602f] dp2acc.mixed.high r13.w, r11.w, r13.w, r13.z
248[668c802f_402e602f] dp2acc.mixed.high r11.w, r11.w, r6.y, r11.z
249[63880009_0009003f] mad.f32 r2.y, r15.w, r4.x, r2.y
250[668e0028_40276028] dp2acc.mixed.high r10.x, r10.x, r7.x, r9.w
251[669c0037_00376030] dp2acc.mixed.low r13.w, r12.x, r14.x, r13.w
252[668d082f_002f6030] (nop1) dp2acc.mixed.low r11.w, r12.x, r6.z, r11.w
253[668e8028_00286029] dp2acc.mixed.low r10.x, r10.y, r7.y, r10.x
254[669c0038_40376030] dp2acc.mixed.high r14.x, r12.x, r14.x, r13.w
255[668d0830_402f6030] (nop1) dp2acc.mixed.high r12.x, r12.x, r6.z, r11.w
256[668e8029_40286029] dp2acc.mixed.high r10.y, r10.y, r7.y, r10.x
257[669d8038_00386031] dp2acc.mixed.low r14.x, r12.y, r14.w, r14.x
258[668d8830_00306031] (nop1) dp2acc.mixed.low r12.x, r12.y, r6.w, r12.x
259[668f0029_0029602a] dp2acc.mixed.low r10.y, r10.z, r7.z, r10.y
260[669d803b_40386031] dp2acc.mixed.high r14.w, r12.y, r14.w, r14.x
261[668d8831_40306031] (nop1) dp2acc.mixed.high r12.y, r12.y, r6.w, r12.x
262[668f002a_4029602a] dp2acc.mixed.high r10.z, r10.z, r7.z, r10.y
263[669e003b_003b6032] dp2acc.mixed.low r14.w, r12.z, r15.x, r14.w
264[668e0831_00316032] (nop1) dp2acc.mixed.low r12.y, r12.z, r7.x, r12.y
265[4250002a_00d1002a] sub.u r10.z, r10.z, r52.y
266[669e003c_403b6032] dp2acc.mixed.high r15.x, r12.z, r15.x, r14.w
267[668e0832_40316032] (nop1) dp2acc.mixed.high r12.z, r12.z, r7.x, r12.y
268[2014402a_0000002a] cov.s32f32 r10.z, r10.z
269[669e803c_003c6033] dp2acc.mixed.low r15.x, r12.w, r15.y, r15.x
270[668e8832_00326033] (nop1) dp2acc.mixed.low r12.z, r12.w, r7.y, r12.z
271[63888007_0007002a] mad.f32 r1.w, r10.z, r4.y, r1.w
272[669e803d_403c6033] dp2acc.mixed.high r15.y, r12.w, r15.y, r15.x
273[668e8033_4032e033] (nop2) dp2acc.mixed.high r12.w, r12.w, r7.y, r12.z
274[669f003d_003d6034] dp2acc.mixed.low r15.y, r13.x, r15.z, r15.y
275[668f0033_0033e034] (nop2) dp2acc.mixed.low r12.w, r13.x, r7.z, r12.w
276[669f003e_403d6034] dp2acc.mixed.high r15.z, r13.x, r15.z, r15.y
277[668f0034_4033e034] (nop2) dp2acc.mixed.high r13.x, r13.x, r7.z, r12.w
278[4250003e_00d2003e] sub.u r15.z, r15.z, r52.z
279[42580034_00d20034] (nop2) sub.u r13.x, r13.x, r52.z
280[2014403e_0000003e] cov.s32f32 r15.z, r15.z
281[20144034_00000034] cov.s32f32 r13.x, r13.x
282[00000100_00000000] (rpt1)nop
283[639c8008_0008003e] mad.f32 r2.x, r15.z, r14.y, r2.x
284[639d0006_00060034] mad.f32 r1.z, r13.x, r14.z, r1.z
285[01000000_ffffff02] jump #l31
286[429808f8_100c0005] l286:
286[429808f8_100c0005] (nop3) cmps.u.lt p0.x, r1.y, c3.x
287[00000200_00000000] (rpt2)nop
288[06820000_00000000] predt
289[46f000d3_2010100e] shr.b r52.w, c3.z, 16
290[465000d4_100e00c1] mull.u r53.x, r48.y, c3.z
291[46f000d5_201000c1] shr.b r53.y, r48.y, 16
292[465000d3_00d300c1] mull.u r52.w, r48.y, r52.w
293[465000d5_00d5100e] mull.u r53.y, c3.z, r53.y
294[46d000d3_201000d3] shl.b r52.w, r52.w, 16
295[46d000d5_201000d5] shl.b r53.y, r53.y, 16
296[421000d3_00d400d3] add.u r52.w, r52.w, r53.x
297[421000d5_00d300d5] add.u r53.y, r53.y, r52.w
298[46d00021_20020000] shl.b r8.y, r0.x, 2
299[202cc022_00000008] mov.u32u32 r8.z, c2.x
300[202cc023_00000009] mov.u32u32 r8.w, c2.y
301[00000000_00000000] nop
302[42181821_002100d5] (ss)(nop3) add.u r8.y, r53.y, r8.y
303[00000200_00000000] (rpt2)nop
304[c0d64521_0180001a] stg.a.u32 g[r8.z+(r8.y<<2)], r3.y, 1
305[07820000_00000000] prede
306[00000600_00000000] (rpt6)nop
307[42100024_20010005] add.u r9.x, r1.y, 1
308[42100025_20020005] add.u r9.y, r1.y, 2
309[42100826_20030005] (nop1) add.u r9.z, r1.y, 3
310[4290404e_100c0024] cmps.u.lt hr19.z, r9.x, c3.x
311[429000f8_100c0024] cmps.u.lt p0.x, r9.x, c3.x
312[4290494f_100c0025] (rpt1)cmps.u.lt hr19.w, (r)r9.y, c3.x
313[00000300_00000000] (rpt3)nop
314[06820000_00000000] predt
315[46f000d6_2010100e] shr.b r53.z, c3.z, 16
316[465000d7_100e00c1] mull.u r53.w, r48.y, c3.z
317[46f000d8_201000c1] shr.b r54.x, r48.y, 16
318[465000d6_00d600c1] mull.u r53.z, r48.y, r53.z
319[465000d8_00d8100e] mull.u r54.x, c3.z, r54.x
320[46d000d6_201000d6] shl.b r53.z, r53.z, 16
321[46d000d8_201000d8] shl.b r54.x, r54.x, 16
322[421000d6_00d700d6] add.u r53.z, r53.z, r53.w
323[421000d8_00d600d8] add.u r54.x, r54.x, r53.z
324[421000d8_200100d8] add.u r54.x, r54.x, 1
325[46d00029_20020000] shl.b r10.y, r0.x, 2
326[202cc02a_00000008] mov.u32u32 r10.z, c2.x
327[202cc02b_00000009] mov.u32u32 r10.w, c2.y
328[00000000_00000000] nop
329[42181829_002900d8] (ss)(nop3) add.u r10.y, r54.x, r10.y
330[00000200_00000000] (rpt2)nop
331[c0d65529_01800016] stg.a.u32 g[r10.z+(r10.y<<2)], r2.w, 1
332[07820000_00000000] prede
333[00000600_00000000] (rpt6)nop
334[429808f8_100c0025] (nop3) cmps.u.lt p0.x, r9.y, c3.x
335[00000200_00000000] (rpt2)nop
336[06820000_00000000] predt
337[46f000d9_2010100e] shr.b r54.y, c3.z, 16
338[465000da_100e00c1] mull.u r54.z, r48.y, c3.z
339[46f000db_201000c1] shr.b r54.w, r48.y, 16
340[465000d9_00d900c1] mull.u r54.y, r48.y, r54.y
341[465000db_00db100e] mull.u r54.w, c3.z, r54.w
342[46d000d9_201000d9] shl.b r54.y, r54.y, 16
343[46d000db_201000db] shl.b r54.w, r54.w, 16
344[421000d9_00da00d9] add.u r54.y, r54.y, r54.z
345[421000db_00d900db] add.u r54.w, r54.w, r54.y
346[421000db_200200db] add.u r54.w, r54.w, 2
347[46d0002c_20020000] shl.b r11.x, r0.x, 2
348[202cc02d_00000008] mov.u32u32 r11.y, c2.x
349[202cc02e_00000009] mov.u32u32 r11.z, c2.y
350[00000000_00000000] nop
351[4218182c_002c00db] (ss)(nop3) add.u r11.x, r54.w, r11.x
352[00000200_00000000] (rpt2)nop
353[c0d65b2c_01800012] stg.a.u32 g[r11.y+(r11.x<<2)], r2.y, 1
354[07820000_00000000] prede
355[00000600_00000000] (rpt6)nop
356[429808f8_100c0026] (nop3) cmps.u.lt p0.x, r9.z, c3.x
357[00000200_00000000] (rpt2)nop
358[06820000_00000000] predt
359[46f000dc_2010100e] shr.b r55.x, c3.z, 16
360[465000dd_100e00c1] mull.u r55.y, r48.y, c3.z
361[465000dc_00dc00c1] mull.u r55.x, r48.y, r55.x
362[46d000dc_201000dc] shl.b r55.x, r55.x, 16
363[46f000c1_201000c1] shr.b r48.y, r48.y, 16
364[421000dc_00dd00dc] add.u r55.x, r55.x, r55.y
365[465000c1_00c1100e] mull.u r48.y, c3.z, r48.y
366[46d000c1_201000c1] shl.b r48.y, r48.y, 16
367[421000c1_00dc00c1] add.u r48.y, r48.y, r55.x
368[421000c1_200300c1] add.u r48.y, r48.y, 3
369[46d0002f_20020000] shl.b r11.w, r0.x, 2
370[202cc030_00000008] mov.u32u32 r12.x, c2.x
371[202cc031_00000009] mov.u32u32 r12.y, c2.y
372[00000000_00000000] nop
373[4218182f_002f00c1] (ss)(nop3) add.u r11.w, r48.y, r11.w
374[00000200_00000000] (rpt2)nop
375[c0d6612f_0180000e] stg.a.u32 g[r12.x+(r11.w<<2)], r1.w, 1
376[07820000_00000000] prede
377[00000600_00000000] (rpt6)nop
378[429040c0_100d00c6] cmps.u.lt hr48.x, r49.z, c3.y
379[429000fa_100c0005] cmps.u.lt p0.z, r1.y, c3.x
380[42ad18f9_200000c0] (ss)(nop3) cmps.s.ne p0.y, hr48.x, h(0)
381[00000200_00000000] (rpt2)nop
382[00b0a020_00000011] brao !p0.y, !p0.z, #l399
383[46f000c1_2010100e] shr.b r48.y, c3.z, 16
384[465000c2_100e00c6] mull.u r48.z, r49.z, c3.z
385[46f000c3_201000c6] shr.b r48.w, r49.z, 16
386[465000c1_00c100c6] mull.u r48.y, r49.z, r48.y
387[465000c3_00c3100e] mull.u r48.w, c3.z, r48.w
388[46d000c1_201000c1] shl.b r48.y, r48.y, 16
389[46d000c3_201000c3] shl.b r48.w, r48.w, 16
390[421000c1_00c200c1] add.u r48.y, r48.y, r48.z
391[421000c3_00c100c3] add.u r48.w, r48.w, r48.y
392[46d00032_20020000] shl.b r12.z, r0.x, 2
393[202cc033_00000008] mov.u32u32 r12.w, c2.x
394[202cc034_00000009] mov.u32u32 r13.x, c2.y
395[00000000_00000000] nop
396[42181832_003200c3] (ss)(nop3) add.u r12.z, r48.w, r12.z
397[00000200_00000000] (rpt2)nop
398[c0d66732_01800018] stg.a.u32 g[r12.w+(r12.z<<2)], r3.x, 1
399[4b8808f8_004e00c0] l399:
399[4b8808f8_004e00c0] (jp)(nop3) and.b p0.x, hr48.x, hr19.z
400[00000200_00000000] (rpt2)nop
401[06820000_00000000] predt
402[46f000c4_2010100e] shr.b r49.x, c3.z, 16
403[465000c5_100e00c6] mull.u r49.y, r49.z, c3.z
404[46f000c7_201000c6] shr.b r49.w, r49.z, 16
405[465000c4_00c400c6] mull.u r49.x, r49.z, r49.x
406[465000c7_00c7100e] mull.u r49.w, c3.z, r49.w
407[46d000c4_201000c4] shl.b r49.x, r49.x, 16
408[46d000c7_201000c7] shl.b r49.w, r49.w, 16
409[421000c4_00c500c4] add.u r49.x, r49.x, r49.y
410[421000c7_00c400c7] add.u r49.w, r49.w, r49.x
411[421000c7_200100c7] add.u r49.w, r49.w, 1
412[46d00035_20020000] shl.b r13.y, r0.x, 2
413[202cc036_00000008] mov.u32u32 r13.z, c2.x
414[202cc037_00000009] mov.u32u32 r13.w, c2.y
415[00000000_00000000] nop
416[42181835_003500c7] (ss)(nop3) add.u r13.y, r49.w, r13.y
417[00000200_00000000] (rpt2)nop
418[c0d66d35_01800014] stg.a.u32 g[r13.z+(r13.y<<2)], r2.z, 1
419[07820000_00000000] prede
420[00000600_00000000] (rpt6)nop
421[438808f8_004f00c0] (nop3) and.b p0.x, hr48.x, hr19.w
422[00000200_00000000] (rpt2)nop
423[06820000_00000000] predt
424[46f000c8_2010100e] shr.b r50.x, c3.z, 16
425[465000c9_100e00c6] mull.u r50.y, r49.z, c3.z
426[46f000ca_201000c6] shr.b r50.z, r49.z, 16
427[465000c8_00c800c6] mull.u r50.x, r49.z, r50.x
428[465000ca_00ca100e] mull.u r50.z, c3.z, r50.z
429[46d000c8_201000c8] shl.b r50.x, r50.x, 16
430[46d000ca_201000ca] shl.b r50.z, r50.z, 16
431[421000c8_00c900c8] add.u r50.x, r50.x, r50.y
432[421000ca_00c800ca] add.u r50.z, r50.z, r50.x
433[421000ca_200200ca] add.u r50.z, r50.z, 2
434[46d00038_20020000] shl.b r14.x, r0.x, 2
435[202cc039_00000008] mov.u32u32 r14.y, c2.x
436[202cc03a_00000009] mov.u32u32 r14.z, c2.y
437[00000000_00000000] nop
438[42181838_003800ca] (ss)(nop3) add.u r14.x, r50.z, r14.x
439[00000200_00000000] (rpt2)nop
440[c0d67338_01800010] stg.a.u32 g[r14.y+(r14.x<<2)], r2.x, 1
441[07820000_00000000] prede
442[00000600_00000000] (rpt6)nop
443[438808f8_005000c0] (nop3) and.b p0.x, hr48.x, hr20.x
444[00000200_00000000] (rpt2)nop
445[06820000_00000000] predt
446[46f000cb_2010100e] shr.b r50.w, c3.z, 16
447[465000cc_100e00c6] mull.u r51.x, r49.z, c3.z
448[465000cb_00cb00c6] mull.u r50.w, r49.z, r50.w
449[46d000cb_201000cb] shl.b r50.w, r50.w, 16
450[46f000c6_201000c6] shr.b r49.z, r49.z, 16
451[421000cb_00cc00cb] add.u r50.w, r50.w, r51.x
452[465000c6_00c6100e] mull.u r49.z, c3.z, r49.z
453[46d000c6_201000c6] shl.b r49.z, r49.z, 16
454[421000c6_00cb00c6] add.u r49.z, r49.z, r50.w
455[421000c6_200300c6] add.u r49.z, r49.z, 3
456[46d00000_20020000] shl.b r0.x, r0.x, 2
457[202cc03b_00000008] mov.u32u32 r14.w, c2.x
458[202cc03c_00000009] mov.u32u32 r15.x, c2.y
459[00000000_00000000] nop
460[42181800_000000c6] (ss)(nop3) add.u r0.x, r49.z, r0.x
461[00000200_00000000] (rpt2)nop
462[c0d67700_0180000c] stg.a.u32 g[r14.w+(r0.x<<2)], r1.z, 1
463[07820000_00000000] prede
464[08000600_00000000] l464:
464[08000600_00000000] (jp)(rpt6)nop
465[03000000_00000000] end
466[00000000_00000000] nop
467[00000000_00000000] nop
468[00000000_00000000] nop
469[00000000_00000000] nop
470[00000000_00000000] nop
471[00000000_00000000] nop
472[00000000_00000000] nop
473[00000000_00000000] nop
474[00000000_00000000] nop
475[00000000_00000000] nop
476[00000000_00000000] nop
477[00000000_00000000] nop
478[00000000_00000000] nop
479[00000000_00000000] nop
