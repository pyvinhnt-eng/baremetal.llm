  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[46f000c3_20021007] shr.b r48.w, c1.w, 2
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[204cc0c4_00000000] mov.u32u32 r49.x, 0
  8[20244003_00000006] mov.f32f32 r0.w, c1.z
  9[204cc006_00000000] mov.u32u32 r1.z, 0
 10[204cc009_00000000] mov.u32u32 r2.y, 0
 11[204cc008_00000000] mov.u32u32 r2.x, 0
 12[204cc007_00000000] mov.u32u32 r1.w, 0
 13[42181804_000000c0] (ss)(nop3) add.u r1.x, r48.x, r0.x
 14[46d00005_20020004] shl.b r1.y, r1.x, 2
 15[42180004_00041010] (nop2) add.u r1.x, c4.x, r1.x
 16[429000f8_10080005] cmps.u.lt p0.x, r1.y, c2.x
 17[429340ca_100600c4] l17:
 17[429340ca_100600c4] cmps.u.ge hr50.z, r49.x, c1.z
 18[42ad18f9_200000ca] (ss)(nop3) cmps.s.ne p0.y, hr50.z, h(0)
 19[00000200_00000000] (rpt2)nop
 20[00a00000_000001a9] br p0.y, #l445
 21[425000c6_00c41006] sub.u r49.z, c1.z, r49.x
 22[42d000c6_00c62010] min.u r49.z, 16, r49.z
 23[e09a0000_00000000] fence.r.w
 24[300cd00a_00000000] (sy)(ss)mov.u32u32 r2.z, r0.x
 25[e0420000_00000000] bar.g
 26[10001000_00000000] (sy)(ss)nop
 27[465808c7_201300c6] l27:
 27[465808c7_201300c6] (nop3) mull.u r49.w, r49.z, 19
 28[00000200_00000000] (rpt2)nop
 29[429b18f9_00c7000a] (ss)(nop3) cmps.u.ge p0.y, r2.z, r49.w
 30[00000200_00000000] (rpt2)nop
 31[00a00000_0000004c] br p0.y, #l107
 32[42180c0b_2001000a] (nop3) add.u (sat)r2.w, r2.z, 1
 33[4390000c_1022000b] and.b r3.x, r2.w, c8.z
 34[46f8000b_2010000b] (nop2) shr.b r2.w, r2.w, 16
 35[4650000d_1023000c] mull.u r3.y, r3.x, c8.w
 36[4650000f_1023000b] mull.u r3.w, r2.w, c8.w
 37[4650000e_1021000c] mull.u r3.z, r3.x, c8.y
 38[46500010_1021000b] mull.u r4.x, r2.w, c8.y
 39[46f8080d_2010000d] (nop3) shr.b r3.y, r3.y, 16
 40[4218080f_000d000f] (nop3) add.u r3.w, r3.w, r3.y
 41[43900011_1022000f] and.b r4.y, r3.w, c8.z
 42[46f8000f_2010000f] (nop2) shr.b r3.w, r3.w, 16
 43[4218080e_0011000e] (nop3) add.u r3.z, r3.z, r4.y
 44[46f8080e_2010000e] (nop3) shr.b r3.z, r3.z, 16
 45[4218080e_000f000e] (nop3) add.u r3.z, r3.z, r3.w
 46[42180810_000e0010] (nop3) add.u r4.x, r4.x, r3.z
 47[46f80810_20040010] (nop3) shr.b r4.x, r4.x, 4
 48[46500812_20130010] (nop1) mull.u r4.z, r4.x, 19
 49[61880012_00121020] madsh.m16 r4.z, c8.x, r4.x, r4.z
 50[42180010_001000c4] (nop2) add.u r4.x, r49.x, r4.x
 51[42580812_0012000a] (nop3) sub.u r4.z, r2.z, r4.z
 52[429808f9_20100012] (nop3) cmps.u.lt p0.y, r4.z, 16
 53[00000200_00000000] (rpt2)nop
 54[00b00000_0000000c] br !p0.y, #l66
 55[46500013_20490010] mull.u r4.w, r4.x, 73
 56[46d00012_20020012] shl.b r4.z, r4.z, 2
 57[61880010_00131024] madsh.m16 r4.x, c9.x, r4.x, r4.w
 58[202cc014_00000002] mov.u32u32 r5.x, c0.z
 59[202cc015_00000003] mov.u32u32 r5.y, c0.w
 60[00000000_00000000] nop
 61[42180810_00102001] (nop3) add.u r4.x, 1, r4.x
 62[42180810_00120010] (nop3) add.u r4.x, r4.x, r4.z
 63[00000200_00000000] (rpt2)nop
 64[c0060016_04c50021] ldg.a.u32 r5.z, g[r5.x+(r4.x<<2)], 4
 65[01000000_00000023] jump #l100
 66[4abc08f9_20100012] l66:
 66[4abc08f9_20100012] (jp)(nop3) cmps.s.eq p0.y, r4.z, 16
 67[00000200_00000000] (rpt2)nop
 68[00b00000_0000000a] br !p0.y, #l78
 69[4650001a_20490010] mull.u r6.z, r4.x, 73
 70[202cc01b_00000002] mov.u32u32 r6.w, c0.z
 71[61880010_001a1024] madsh.m16 r4.x, c9.x, r4.x, r6.z
 72[202cc01c_00000003] mov.u32u32 r7.x, c0.w
 73[00000100_00000000] (rpt1)nop
 74[42180810_00102041] (nop3) add.u r4.x, 65, r4.x
 75[00000200_00000000] (rpt2)nop
 76[c0060016_04c6c021] ldg.a.u32 r5.z, g[r6.w+(r4.x<<2)], 4
 77[01000000_00000017] jump #l100
 78[4abc08f8_20110012] l78:
 78[4abc08f8_20110012] (jp)(nop3) cmps.s.eq p0.x, r4.z, 17
 79[00000200_00000000] (rpt2)nop
 80[06820000_00000000] predt
 81[4650001d_20490010] mull.u r7.y, r4.x, 73
 82[202cc01e_00000002] mov.u32u32 r7.z, c0.z
 83[61880010_001d1024] madsh.m16 r4.x, c9.x, r4.x, r7.y
 84[202cc01f_00000003] mov.u32u32 r7.w, c0.w
 85[00000100_00000000] (rpt1)nop
 86[42180810_00102045] (nop3) add.u r4.x, 69, r4.x
 87[00000200_00000000] (rpt2)nop
 88[c0060016_04c78021] ldg.a.u32 r5.z, g[r7.z+(r4.x<<2)], 4
 89[07020000_00000000] predf
 90[46500020_20490010] mull.u r8.x, r4.x, 73
 91[202cc021_00000002] mov.u32u32 r8.y, c0.z
 92[202cc022_00000003] mov.u32u32 r8.z, c0.w
 93[61880010_00201024] madsh.m16 r4.x, c9.x, r4.x, r8.x
 94[204cc019_00000000] mov.u32u32 r6.y, 0
 95[204cc018_00000000] mov.u32u32 r6.x, 0
 96[204cc017_00000000] mov.u32u32 r5.w, 0
 97[00000200_00000000] (rpt2)nop
 98[c0060016_01c84021] ldg.a.u32 r5.z, g[r8.y+(r4.x<<2)], 1
 99[07820000_00000000] prede
100[08000600_00000000] l100:
100[08000600_00000000] (jp)(rpt6)nop
101[46d00023_2004000a] shl.b r8.w, r2.z, 4
102[429000f8_10080005] cmps.u.lt p0.x, r1.y, c2.x
103[4218080a_2040000a] (nop3) add.u r2.z, r2.z, 64
104[00000000_00000000] nop
105[d1064700_0480002c] (sy)stl.u32 l[r8.w], r5.z, 4
106[01000000_ffffffb1] jump #l27
107[280cc0c8_000000c4] l107:
107[280cc0c8_000000c4] (jp)mov.u32u32 r50.x, r49.x
108[e09a0000_00000000] fence.r.w
109[f0421000_00000000] (sy)(ss)bar.g
110[10001000_00000000] (sy)(ss)nop
111[421000c9_00c600c4] l111:
111[421000c9_00c600c4] add.u r50.y, r49.x, r49.z
112[429040d4_00c900c8] cmps.u.lt hr53.x, r50.x, r50.y
113[42ad18f9_200000d4] (ss)(nop3) cmps.s.ne p0.y, hr53.x, h(0)
114[00000200_00000000] (rpt2)nop
115[00906020_00000148] brao !p0.x, !p0.y, #l443
116[425000cb_00c400c8] sub.u r50.w, r50.x, r49.x
117[46f000cd_201000cb] shr.b r51.y, r50.w, 16
118[465000d3_213000cb] mull.u r52.w, r50.w, 304
119[465000cf_00cd2130] mull.u r51.w, 304, r51.y
120[46d000d1_201000cf] shl.b r52.y, r51.w, 16
121[421000d5_00d300d1] add.u r53.y, r52.y, r52.w
122[204cc0d6_00000000] mov.u32u32 r53.z, 0
123[46f000cc_201000cb] shr.b r51.x, r50.w, 16
124[465000d2_201300cb] mull.u r52.z, r50.w, 19
125[465000ce_00cc2013] mull.u r51.z, 19, r51.x
126[46d000d0_201000ce] shl.b r52.x, r51.z, 16
127[421000d4_00d200d0] add.u r53.x, r52.x, r52.z
128[43900024_10090004] and.b r9.x, r1.x, c2.y
129[202cc026_00000000] mov.u32u32 r9.z, c0.x
130[202cc027_00000001] mov.u32u32 r9.w, c0.y
131[204cc03f_00000000] mov.u32u32 r15.w, 0
132[46500025_10060024] mull.u r9.y, r9.x, c1.z
133[204cc00a_00000000] mov.u32u32 r2.z, 0
134[200cd028_000000d5] (ss)mov.u32u32 r10.x, r53.y
135[61818025_00250024] madsh.m16 r9.y, r9.x, r0.w, r9.y
136[204cc002_00000000] mov.u32u32 r0.z, 0
137[61920024_00251006] madsh.m16 r9.x, c1.z, r9.x, r9.y
138[204cc001_00000000] mov.u32u32 r0.y, 0
139[00000100_00000000] (rpt1)nop
140[c0460029_048a0201] ldl.u32 r10.y, l[r10.x+256], 4
141[c0460032_048a0221] ldl.u32 r12.z, l[r10.x+272], 4
142[c0460036_018a0241] ldl.u32 r13.z, l[r10.x+288], 1
143[42180824_00c80024] (nop3) add.u r9.x, r9.x, r50.x
144[46d8002d_20020024] (nop2) shl.b r11.y, r9.x, 2
145[c006002e_04c9a049] ldg.a.u32 r11.z, g[r9.z+(r9.x<<4)], 4
146[46d01937_20100029] (ss)(rpt1)shl.b r13.w, (r)r10.y, 16
147[47100029_20100029] ashr.b r10.y, r10.y, 16
148[46d00039_2010002b] shl.b r14.y, r10.w, 16
149[47100937_20100037] (rpt1)ashr.b r13.w, (r)r13.w, 16
150[4710002a_2010002a] ashr.b r10.z, r10.z, 16
151[47100039_20100039] ashr.b r14.y, r14.y, 16
152[42100037_00290037] add.u r13.w, r13.w, r10.y
153[46d0003a_2010002c] shl.b r14.z, r11.x, 16
154[4710002b_2010002b] ashr.b r10.w, r10.w, 16
155[46d0003b_20100032] shl.b r14.w, r12.z, 16
156[42100037_00380037] add.u r13.w, r13.w, r14.x
157[4710003a_2010003a] ashr.b r14.z, r14.z, 16
158[4710002c_2010002c] ashr.b r11.x, r11.x, 16
159[4710003b_2010003b] ashr.b r14.w, r14.w, 16
160[42100037_002a0037] add.u r13.w, r13.w, r10.z
161[46d0003c_20100033] shl.b r15.x, r12.w, 16
162[47100032_20100032] ashr.b r12.z, r12.z, 16
163[46d0003d_20100034] shl.b r15.y, r13.x, 16
164[42100037_00390037] add.u r13.w, r13.w, r14.y
165[4710003c_2010003c] ashr.b r15.x, r15.x, 16
166[47100033_20100033] ashr.b r12.w, r12.w, 16
167[4710003d_2010003d] ashr.b r15.y, r15.y, 16
168[42100037_002b0037] add.u r13.w, r13.w, r10.w
169[46d0003e_20100035] shl.b r15.z, r13.y, 16
170[47100934_20100034] (rpt1)ashr.b r13.x, (r)r13.x, 16
171[42100037_003a0037] add.u r13.w, r13.w, r14.z
172[4718003e_2010003e] (nop2) ashr.b r15.z, r15.z, 16
173[42180837_002c0037] (nop3) add.u r13.w, r13.w, r11.x
174[42180837_003b0037] (nop3) add.u r13.w, r13.w, r14.w
175[42180837_00320037] (nop3) add.u r13.w, r13.w, r12.z
176[42180837_003c0037] (nop3) add.u r13.w, r13.w, r15.x
177[42180837_00330037] (nop3) add.u r13.w, r13.w, r12.w
178[42180837_003d0037] (nop3) add.u r13.w, r13.w, r15.y
179[42180837_00340037] (nop3) add.u r13.w, r13.w, r13.x
180[42180837_003e0037] (nop3) add.u r13.w, r13.w, r15.z
181[42100037_00350037] add.u r13.w, r13.w, r13.y
182[46d000d7_200200d6] l182:
182[46d000d7_200200d6] shl.b r53.w, r53.z, 2
183[421000d7_00d700d4] add.u r53.w, r53.x, r53.w
184[4210000c_00d6002d] add.u r3.x, r11.y, r53.z
185[421000d6_200100d6] add.u r53.z, r53.z, 1
186[204cc00e_00000000] mov.u32u32 r3.z, 0
187[204cc014_00000000] mov.u32u32 r5.x, 0
188[204cc01b_00000000] mov.u32u32 r6.w, 0
189[46d0000d_2002000c] shl.b r3.y, r3.x, 2
190[204cc021_00000000] mov.u32u32 r8.y, 0
191[204cc00b_03030303] mov.u32u32 r2.w, 0x3030303
192[46d01019_200400d7] (ss)shl.b r6.y, r53.w, 4
193[42100013_2001000d] add.u r4.w, r3.y, 1
194[4210001a_2002000d] add.u r6.z, r3.y, 2
195[42100020_2003000d] add.u r8.x, r3.y, 3
196[a0003f0f_0000001b] isam.1d (u32)(xyzw)r3.w, r3.y, s#0, t#0
197[429b00f9_200400d6] (nop2) cmps.u.ge p0.y, r53.z, 4
198[c0460032_04864001] ldl.u32 r12.z, l[r6.y], 4
199[00000000_00000000] nop
200[a0003f15_00000027] isam.1d (u32)(xyzw)r5.y, r4.w, s#0, t#0
201[00000000_00000000] nop
202[a0003f1c_00000035] isam.1d (u32)(xyzw)r7.x, r6.z, s#0, t#0
203[00000000_00000000] nop
204[a0003f22_00000041] isam.1d (u32)(xyzw)r8.z, r8.x, s#0, t#0
205[53900026_1025000f] (sy)and.b r9.z, r3.w, c9.y
206[6407842a_000b3002] shrm r10.z, 2, r3.w, r2.w
207[43900038_10250015] and.b r14.x, r5.y, c9.y
208[6407842b_000b3004] shrm r10.w, 4, r3.w, r2.w
209[640a843c_000b3002] shrm r15.x, 2, r5.y, r2.w
210[640a843d_000b3004] shrm r15.y, 4, r5.y, r2.w
211[4390003e_1025001c] and.b r15.z, r7.x, c9.y
212[200cd01b_00000032] (ss)mov.u32u32 r6.w, r12.z
213[4390000e_10250022] and.b r3.z, r8.z, c9.y
214[6407840f_000b3006] shrm r3.w, 6, r3.w, r2.w
215[669f0001_00016032] dp2acc.mixed.low r0.y, r12.z, r15.z, r0.y
216[6693000a_000a601b] dp2acc.mixed.low r2.z, r6.w, r9.z, r2.z
217[200cc01b_00000032] mov.u32u32 r6.w, r12.z
218[6687003f_003f6032] dp2acc.mixed.low r15.w, r12.z, r3.z, r15.w
219[640e040c_000b3002] shrm r3.x, 2, r7.x, r2.w
220[64110413_000b3002] shrm r4.w, 2, r8.z, r2.w
221[66930026_400a601b] dp2acc.mixed.high r9.z, r6.w, r9.z, r2.z
222[200cc01b_00000032] mov.u32u32 r6.w, r12.z
223[640a8415_000b3006] shrm r5.y, 6, r5.y, r2.w
224[669f003e_40016032] dp2acc.mixed.high r15.z, r12.z, r15.z, r0.y
225[66950026_00266033] dp2acc.mixed.low r9.z, r12.w, r10.z, r9.z
226[669c0002_0002601b] dp2acc.mixed.low r0.z, r6.w, r14.x, r0.z
227[200cc01b_00000032] mov.u32u32 r6.w, r12.z
228[66870032_403f6032] dp2acc.mixed.high r12.z, r12.z, r3.z, r15.w
229[6695002a_40266033] dp2acc.mixed.high r10.z, r12.w, r10.z, r9.z
230[c0460026_04864021] ldl.u32 r9.z, l[r6.y+16], 4
231[6686003e_003e6033] dp2acc.mixed.low r15.z, r12.w, r3.x, r15.z
232[669c0038_4002601b] dp2acc.mixed.high r14.x, r6.w, r14.x, r0.z
233[200cc002_00000035] mov.u32u32 r0.z, r13.y
234[6695802a_002a6034] dp2acc.mixed.low r10.z, r13.x, r10.w, r10.z
235[66898032_00326033] dp2acc.mixed.low r12.z, r12.w, r4.w, r12.z
236[669e0038_00386033] dp2acc.mixed.low r14.x, r12.w, r15.x, r14.x
237[640e040d_000b3004] shrm r3.y, 4, r7.x, r2.w
238[6695802b_402a6034] dp2acc.mixed.high r10.w, r13.x, r10.w, r10.z
239[64110414_000b3004] shrm r5.x, 4, r8.z, r2.w
240[669e003c_40386033] dp2acc.mixed.high r15.x, r12.w, r15.x, r14.x
241[6686000c_403e6033] dp2acc.mixed.high r3.x, r12.w, r3.x, r15.z
242[6687802b_002b6002] dp2acc.mixed.low r10.w, r0.z, r3.w, r10.w
243[200cc002_00000035] mov.u32u32 r0.z, r13.y
244[669e803c_003c6034] dp2acc.mixed.low r15.x, r13.x, r15.y, r15.x
245[66898033_40326033] dp2acc.mixed.high r12.w, r12.w, r4.w, r12.z
246[4390003e_10250016] and.b r15.z, r5.z, c9.y
247[6687800f_402b6002] dp2acc.mixed.high r3.w, r0.z, r3.w, r10.w
248[669e803d_403c6034] dp2acc.mixed.high r15.y, r13.x, r15.y, r15.x
249[200cc002_00000035] mov.u32u32 r0.z, r13.y
250[6686800c_000c6034] dp2acc.mixed.low r3.x, r13.x, r3.y, r3.x
251[668a0033_00336034] dp2acc.mixed.low r12.w, r13.x, r5.x, r12.w
252[43900039_10250010] and.b r14.y, r4.x, c9.y
253[668a803d_003d6002] dp2acc.mixed.low r15.y, r0.z, r5.y, r15.y
254[200cc002_00000035] mov.u32u32 r0.z, r13.y
255[640b043f_000b3002] shrm r15.w, 2, r5.z, r2.w
256[640e041c_000b3006] shrm r7.x, 6, r7.x, r2.w
257[64110422_000b3006] shrm r8.z, 6, r8.z, r2.w
258[668a8015_403d6002] dp2acc.mixed.high r5.y, r0.z, r5.y, r15.y
259[6686800d_400c6034] dp2acc.mixed.high r3.y, r13.x, r3.y, r3.x
260[668a0034_40336034] dp2acc.mixed.high r13.x, r13.x, r5.x, r12.w
261[669c900f_000f6026] (ss)dp2acc.mixed.low r3.w, r9.z, r14.y, r3.w
262[669f0015_00156026] dp2acc.mixed.low r5.y, r9.z, r15.z, r5.y
263[668e000d_000d6035] dp2acc.mixed.low r3.y, r13.y, r7.x, r3.y
264[66910034_00346035] dp2acc.mixed.low r13.x, r13.y, r8.z, r13.x
265[640b0401_000b3004] shrm r0.y, 4, r5.z, r2.w
266[669f003e_40156026] dp2acc.mixed.high r15.z, r9.z, r15.z, r5.y
267[43900002_1025001d] and.b r0.z, r7.y, c9.y
268[669c8039_400f6026] dp2acc.mixed.high r14.y, r9.z, r14.y, r3.w
269[668e001c_400d6035] dp2acc.mixed.high r7.x, r13.y, r7.x, r3.y
270[669f803e_003e6027] dp2acc.mixed.low r15.z, r9.w, r15.w, r15.z
271[4390000f_10250023] and.b r3.w, r8.w, c9.y
272[66910035_40346035] dp2acc.mixed.high r13.y, r13.y, r8.z, r13.x
273[200cc00d_00000026] mov.u32u32 r3.y, r9.z
274[669f803f_403e6027] dp2acc.mixed.high r15.w, r9.w, r15.w, r15.z
275[640e840a_000b3002] shrm r2.z, 2, r7.y, r2.w
276[66878035_00356026] dp2acc.mixed.low r13.y, r9.z, r3.w, r13.y
277[6681001c_001c600d] dp2acc.mixed.low r7.x, r3.y, r0.z, r7.x
278[6680803f_003f6028] dp2acc.mixed.low r15.w, r10.x, r0.y, r15.w
279[200cc00d_00000026] mov.u32u32 r3.y, r9.z
280[6408043c_000b3002] shrm r15.x, 2, r4.x, r2.w
281[640b0416_000b3006] shrm r5.z, 6, r5.z, r2.w
282[66808001_403f6028] dp2acc.mixed.high r0.y, r10.x, r0.y, r15.w
283[66810002_401c600d] dp2acc.mixed.high r0.z, r3.y, r0.z, r7.x
284[66878026_40356026] dp2acc.mixed.high r9.z, r9.z, r3.w, r13.y
285[6411840d_000b3002] shrm r3.y, 2, r8.w, r2.w
286[669e0039_00396027] dp2acc.mixed.low r14.y, r9.w, r15.x, r14.y
287[668b0001_00016029] dp2acc.mixed.low r0.y, r10.y, r5.z, r0.y
288[66850002_00026027] dp2acc.mixed.low r0.z, r9.w, r2.z, r0.z
289[66868026_00266027] dp2acc.mixed.low r9.z, r9.w, r3.y, r9.z
290[6411840e_000b3004] shrm r3.z, 4, r8.w, r2.w
291[6408043d_000b3004] shrm r15.y, 4, r4.x, r2.w
292[640e840c_000b3004] shrm r3.x, 4, r7.y, r2.w
293[669e003c_40396027] dp2acc.mixed.high r15.x, r9.w, r15.x, r14.y
294[668b0016_40016029] dp2acc.mixed.high r5.z, r10.y, r5.z, r0.y
295[6685000a_40026027] dp2acc.mixed.high r2.z, r9.w, r2.z, r0.z
296[200cc001_00000028] mov.u32u32 r0.y, r10.x
297[66868027_40266027] dp2acc.mixed.high r9.w, r9.w, r3.y, r9.z
298[669e803c_003c6028] dp2acc.mixed.low r15.x, r10.x, r15.y, r15.x
299[64118423_000b3006] shrm r8.w, 6, r8.w, r2.w
300[6686000a_000a6001] dp2acc.mixed.low r2.z, r0.y, r3.x, r2.z
301[66870027_00276028] dp2acc.mixed.low r9.w, r10.x, r3.z, r9.w
302[200cc001_00000028] mov.u32u32 r0.y, r10.x
303[64080410_000b3006] shrm r4.x, 6, r4.x, r2.w
304[640e841d_000b3006] shrm r7.y, 6, r7.y, r2.w
305[669e803d_403c6028] dp2acc.mixed.high r15.y, r10.x, r15.y, r15.x
306[6686000c_400a6001] dp2acc.mixed.high r3.x, r0.y, r3.x, r2.z
307[66870028_40276028] dp2acc.mixed.high r10.x, r10.x, r3.z, r9.w
308[4390003a_10250011] and.b r14.z, r4.y, c9.y
309[6688003d_003d6029] dp2acc.mixed.low r15.y, r10.y, r4.x, r15.y
310[668e800c_000c6029] dp2acc.mixed.low r3.x, r10.y, r7.y, r3.x
311[66918028_00286029] dp2acc.mixed.low r10.x, r10.y, r8.w, r10.x
312[43900034_10250017] and.b r13.x, r5.w, c9.y
313[66880010_403d6029] dp2acc.mixed.high r4.x, r10.y, r4.x, r15.y
314[668e801d_400c6029] dp2acc.mixed.high r7.y, r10.y, r7.y, r3.x
315[66918029_40286029] dp2acc.mixed.high r10.y, r10.y, r8.w, r10.x
316[c0460020_04864041] ldl.u32 r8.x, l[r6.y+32], 4
317[c046000c_04864061] ldl.u32 r3.x, l[r6.y+48], 4
318[64088426_000b3002] shrm r9.z, 2, r4.y, r2.w
319[4390003d_1025001e] and.b r15.y, r7.z, c9.y
320[640b8438_000b3002] shrm r14.x, 2, r5.w, r2.w
321[640f043f_000b3002] shrm r15.w, 2, r7.z, r2.w
322[64088427_000b3004] shrm r9.w, 4, r4.y, r2.w
323[640b8439_000b3004] shrm r14.y, 4, r5.w, r2.w
324[64088411_000b3006] shrm r4.y, 6, r4.y, r2.w
325[640b8417_000b3006] shrm r5.w, 6, r5.w, r2.w
326[43900035_10250018] and.b r13.y, r6.x, c9.y
327[640c0414_000b3002] shrm r5.x, 2, r6.x, r2.w
328[200cd001_00000020] (ss)mov.u32u32 r0.y, r8.x
329[669e801d_001d6020] dp2acc.mixed.low r7.y, r8.x, r15.y, r7.y
330[200cc002_00000021] mov.u32u32 r0.z, r8.y
331[6412040a_000b3004] shrm r2.z, 4, r9.x, r2.w
332[669d0010_00106001] dp2acc.mixed.low r4.x, r0.y, r14.z, r4.x
333[200cc001_00000020] mov.u32u32 r0.y, r8.x
334[669e803d_401d6020] dp2acc.mixed.high r15.y, r8.x, r15.y, r7.y
335[4390003b_10250012] and.b r14.w, r4.z, c9.y
336[640c0415_000b3004] shrm r5.y, 4, r6.x, r2.w
337[669d003a_40106001] dp2acc.mixed.high r14.z, r0.y, r14.z, r4.x
338[200cc001_00000020] mov.u32u32 r0.y, r8.x
339[669f803d_003d6002] dp2acc.mixed.low r15.y, r0.z, r15.w, r15.y
340[200cc002_00000021] mov.u32u32 r0.z, r8.y
341[6693003a_003a6021] dp2acc.mixed.low r14.z, r8.y, r9.z, r14.z
342[669a0016_00166001] dp2acc.mixed.low r5.z, r0.y, r13.x, r5.z
343[200cc001_00000020] mov.u32u32 r0.y, r8.x
344[669f803f_403d6002] dp2acc.mixed.high r15.w, r0.z, r15.w, r15.y
345[66930026_403a6021] dp2acc.mixed.high r9.z, r8.y, r9.z, r14.z
346[200cc002_00000023] mov.u32u32 r0.z, r8.w
347[669a0034_40166001] dp2acc.mixed.high r13.x, r0.y, r13.x, r5.z
348[43900010_10250024] and.b r4.x, r9.x, c9.y
349[66938026_00266022] dp2acc.mixed.low r9.z, r8.z, r9.w, r9.z
350[640f0401_000b3004] shrm r0.y, 4, r7.z, r2.w
351[669c0034_00346021] dp2acc.mixed.low r13.x, r8.y, r14.x, r13.x
352[66880029_00296020] dp2acc.mixed.low r10.y, r8.x, r4.x, r10.y
353[66938027_40266022] dp2acc.mixed.high r9.w, r8.z, r9.w, r9.z
354[6680803f_003f6022] dp2acc.mixed.low r15.w, r8.z, r0.y, r15.w
355[669c0038_40346021] dp2acc.mixed.high r14.x, r8.y, r14.x, r13.x
356[66880020_40296020] dp2acc.mixed.high r8.x, r8.x, r4.x, r10.y
357[66888027_00276002] dp2acc.mixed.low r9.w, r0.z, r4.y, r9.w
358[200cc002_00000023] mov.u32u32 r0.z, r8.w
359[669c8038_00386022] dp2acc.mixed.low r14.x, r8.z, r14.y, r14.x
360[640f041e_000b3006] shrm r7.z, 6, r7.z, r2.w
361[66808001_403f6022] dp2acc.mixed.high r0.y, r8.z, r0.y, r15.w
362[66888011_40276002] dp2acc.mixed.high r4.y, r0.z, r4.y, r9.w
363[669c8039_40386022] dp2acc.mixed.high r14.y, r8.z, r14.y, r14.x
364[200cc002_00000023] mov.u32u32 r0.z, r8.w
365[668f0001_00016023] dp2acc.mixed.low r0.y, r8.w, r7.z, r0.y
366[669d8011_0011600c] dp2acc.mixed.low r4.y, r3.x, r14.w, r4.y
367[4390003e_1025001f] and.b r15.z, r7.w, c9.y
368[668b8039_00396002] dp2acc.mixed.low r14.y, r0.z, r5.w, r14.y
369[200cc002_00000023] mov.u32u32 r0.z, r8.w
370[640c0418_000b3006] shrm r6.x, 6, r6.x, r2.w
371[668f001e_40016023] dp2acc.mixed.high r7.z, r8.w, r7.z, r0.y
372[669d803b_4011600c] dp2acc.mixed.high r14.w, r3.x, r14.w, r4.y
373[668b8017_40396002] dp2acc.mixed.high r5.w, r0.z, r5.w, r14.y
374[64120402_000b3002] shrm r0.z, 2, r9.x, r2.w
375[64120424_000b3006] shrm r9.x, 6, r9.x, r2.w
376[200cc001_0000000c] mov.u32u32 r0.y, r3.x
377[669a8017_0017600c] dp2acc.mixed.low r5.w, r3.x, r13.y, r5.w
378[66810020_00206021] dp2acc.mixed.low r8.x, r8.y, r0.z, r8.x
379[43900011_10250025] and.b r4.y, r9.y, c9.y
380[669f001e_001e6001] dp2acc.mixed.low r7.z, r0.y, r15.z, r7.z
381[669a8035_4017600c] dp2acc.mixed.high r13.y, r3.x, r13.y, r5.w
382[66810021_40206021] dp2acc.mixed.high r8.y, r8.y, r0.z, r8.x
383[200cc001_0000000c] mov.u32u32 r0.y, r3.x
384[640f8416_000b3002] shrm r5.z, 2, r7.w, r2.w
385[668a0035_0035600d] dp2acc.mixed.low r13.y, r3.y, r5.x, r13.y
386[66850021_00216022] dp2acc.mixed.low r8.y, r8.z, r2.z, r8.y
387[64090410_000b3002] shrm r4.x, 2, r4.z, r2.w
388[669f003e_401e6001] dp2acc.mixed.high r15.z, r0.y, r15.z, r7.z
389[668a0014_4035600d] dp2acc.mixed.high r5.x, r3.y, r5.x, r13.y
390[66850022_40216022] dp2acc.mixed.high r8.z, r8.z, r2.z, r8.y
391[6688003b_003b600d] dp2acc.mixed.low r14.w, r3.y, r4.x, r14.w
392[668b003e_003e600d] dp2acc.mixed.low r15.z, r3.y, r5.z, r15.z
393[668a8014_0014600e] dp2acc.mixed.low r5.x, r3.z, r5.y, r5.x
394[66920022_00226023] dp2acc.mixed.low r8.z, r8.w, r9.x, r8.z
395[64090413_000b3004] shrm r4.w, 4, r4.z, r2.w
396[64128419_000b3004] shrm r6.y, 4, r9.y, r2.w
397[668a8015_4014600e] dp2acc.mixed.high r5.y, r3.z, r5.y, r5.x
398[66920023_40226023] dp2acc.mixed.high r8.w, r8.w, r9.x, r8.z
399[640f8417_000b3004] shrm r5.w, 4, r7.w, r2.w
400[66880010_403b600d] dp2acc.mixed.high r4.x, r3.y, r4.x, r14.w
401[668c0015_0015600f] dp2acc.mixed.low r5.y, r3.w, r6.x, r5.y
402[66888023_0023600c] dp2acc.mixed.low r8.w, r3.x, r4.y, r8.w
403[668b0016_403e600d] dp2acc.mixed.high r5.z, r3.y, r5.z, r15.z
404[66898010_0010600e] dp2acc.mixed.low r4.x, r3.z, r4.w, r4.x
405[668c0002_4015600f] dp2acc.mixed.high r0.z, r3.w, r6.x, r5.y
406[6688800c_4023600c] dp2acc.mixed.high r3.x, r3.x, r4.y, r8.w
407[64128418_000b3002] shrm r6.x, 2, r9.y, r2.w
408[668b8016_0016600e] dp2acc.mixed.low r5.z, r3.z, r5.w, r5.z
409[64090412_000b3006] shrm r4.z, 6, r4.z, r2.w
410[640f841f_000b3006] shrm r7.w, 6, r7.w, r2.w
411[668c000c_000c600d] dp2acc.mixed.low r3.x, r3.y, r6.x, r3.x
412[66898013_4010600e] dp2acc.mixed.high r4.w, r3.z, r4.w, r4.x
413[64128425_000b3006] shrm r9.y, 6, r9.y, r2.w
414[668b8017_4016600e] dp2acc.mixed.high r5.w, r3.z, r5.w, r5.z
415[668c000d_400c600d] dp2acc.mixed.high r3.y, r3.y, r6.x, r3.x
416[200cc010_0000000f] mov.u32u32 r4.x, r3.w
417[66890813_0013600f] (nop1) dp2acc.mixed.low r4.w, r3.w, r4.z, r4.w
418[668c800d_000d600e] dp2acc.mixed.low r3.y, r3.z, r6.y, r3.y
419[668f8017_00176010] dp2acc.mixed.low r5.w, r4.x, r7.w, r5.w
420[200cc010_0000000f] mov.u32u32 r4.x, r3.w
421[6689000a_4013600f] dp2acc.mixed.high r2.z, r3.w, r4.z, r4.w
422[668c880e_400d600e] (nop1) dp2acc.mixed.high r3.z, r3.z, r6.y, r3.y
423[668f8801_40176010] (nop1) dp2acc.mixed.high r0.y, r4.x, r7.w, r5.w
424[6692880e_000ee00f] (nop3) dp2acc.mixed.low r3.z, r3.w, r9.y, r3.z
425[6692803f_400e600f] dp2acc.mixed.high r15.w, r3.w, r9.y, r3.z
426[00a00000_00000002] br p0.y, #l428
427[01000000_ffffff0b] jump #l182
428[421000c8_200100c8] l428:
428[421000c8_200100c8] add.u r50.x, r50.x, 1
429[4250000a_0037000a] sub.u r2.z, r2.z, r13.w
430[42500002_00370002] sub.u r0.z, r0.z, r13.w
431[42500001_00370001] sub.u r0.y, r0.y, r13.w
432[4250003f_0037003f] sub.u r15.w, r15.w, r13.w
433[40700b2e_0036002e] (rpt3)mul.f r11.z, (r)r11.z, r13.z
434[2014400a_0000000a] cov.s32f32 r2.z, r2.z
435[20144002_00000002] cov.s32f32 r0.z, r0.z
436[20144001_00000001] cov.s32f32 r0.y, r0.y
437[2014403f_0000003f] cov.s32f32 r15.w, r15.w
438[63970009_0009000a] mad.f32 r2.y, r2.z, r11.z, r2.y
439[63978008_00080002] mad.f32 r2.x, r0.z, r11.w, r2.x
440[63980007_00070001] mad.f32 r1.w, r0.y, r12.x, r1.w
441[63988006_0006003f] mad.f32 r1.z, r15.w, r12.y, r1.z
442[01000000_fffffeb5] jump #l111
443[4a1000c4_201000c4] l443:
443[4a1000c4_201000c4] (jp)add.u r49.x, r49.x, 16
444[01000000_fffffe55] jump #l17
445[06820000_00000000] l445:
445[06820000_00000000] predt
446[202cc01a_00000004] mov.u32u32 r6.z, c1.x
447[202cc01b_00000005] mov.u32u32 r6.w, c1.y
448[00000500_00000000] (rpt5)nop
449[c0d63504_01802012] stg.a.u32 g[r6.z+(r1.x<<4)], r2.y, 1
450[07820000_00000000] prede
451[00000600_00000000] (rpt6)nop
452[4210001c_20010005] add.u r7.x, r1.y, 1
453[4210001d_20020005] add.u r7.y, r1.y, 2
454[4210081e_20030005] (nop1) add.u r7.z, r1.y, 3
455[43100a1c_0005001c] (rpt2)max.u r7.x, (r)r7.x, r1.y
456[00000000_00000000] nop
457[429808f8_1008001c] (nop3) cmps.u.lt p0.x, r7.x, c2.x
458[00000200_00000000] (rpt2)nop
459[06820000_00000000] predt
460[202cc01f_00000004] mov.u32u32 r7.w, c1.x
461[202cc020_00000005] mov.u32u32 r8.x, c1.y
462[00000500_00000000] (rpt5)nop
463[c0d63f04_01802210] stg.a.u32 g[r7.w+(((r1.x<<2)+1)<<2)], r2.x, 1
464[07820000_00000000] prede
465[00000600_00000000] (rpt6)nop
466[429808f8_1008001d] (nop3) cmps.u.lt p0.x, r7.y, c2.x
467[00000200_00000000] (rpt2)nop
468[06820000_00000000] predt
469[202cc021_00000004] mov.u32u32 r8.y, c1.x
470[202cc022_00000005] mov.u32u32 r8.z, c1.y
471[00000500_00000000] (rpt5)nop
472[c0d64304_0180240e] stg.a.u32 g[r8.y+(((r1.x<<2)+2)<<2)], r1.w, 1
473[07820000_00000000] prede
474[00000600_00000000] (rpt6)nop
475[429808f8_1008001e] (nop3) cmps.u.lt p0.x, r7.z, c2.x
476[00000200_00000000] (rpt2)nop
477[06820000_00000000] predt
478[202cc023_00000004] mov.u32u32 r8.w, c1.x
479[202cc024_00000005] mov.u32u32 r9.x, c1.y
480[00000500_00000000] (rpt5)nop
481[c0d64704_0180260c] stg.a.u32 g[r8.w+(((r1.x<<2)+3)<<2)], r1.z, 1
482[07820000_00000000] prede
483[00000600_00000000] (rpt6)nop
484[03000000_00000000] end
485[00000000_00000000] nop
486[00000000_00000000] nop
487[00000000_00000000] nop
488[00000000_00000000] nop
489[00000000_00000000] nop
490[00000000_00000000] nop
491[00000000_00000000] nop
492[00000000_00000000] nop
493[00000000_00000000] nop
494[00000000_00000000] nop
495[00000000_00000000] nop
