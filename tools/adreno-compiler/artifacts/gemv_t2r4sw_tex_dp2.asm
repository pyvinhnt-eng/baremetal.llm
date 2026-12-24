  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[46f000c3_20021007] shr.b r48.w, c1.w, 2
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200700c0] l6:
  6[4ed000c0_200700c0] (jp)shl.b r48.x, r48.x, 7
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
 20[00a00000_000001a1] br p0.y, #l437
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
103[4218080a_2080000a] (nop3) add.u r2.z, r2.z, 128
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
115[00906020_00000140] brao !p0.x, !p0.y, #l435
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
128[46500024_10060004] mull.u r9.x, r1.x, c1.z
129[202cc025_00000000] mov.u32u32 r9.y, c0.x
130[61818024_00240004] madsh.m16 r9.x, r1.x, r0.w, r9.x
131[202cc026_00000001] mov.u32u32 r9.z, c0.y
132[61820024_00241006] madsh.m16 r9.x, c1.z, r1.x, r9.x
133[204cc03d_00000000] mov.u32u32 r15.y, 0
134[200cd02b_000000d5] (ss)mov.u32u32 r10.w, r53.y
135[204cc001_00000000] mov.u32u32 r0.y, 0
136[42100024_00c80024] add.u r9.x, r9.x, r50.x
137[204cc03f_00000000] mov.u32u32 r15.w, 0
138[204cc03e_00000000] mov.u32u32 r15.z, 0
139[00000100_00000000] (rpt1)nop
140[c046002c_048ac201] ldl.u32 r11.x, l[r10.w+256], 4
141[c0460030_048ac221] ldl.u32 r12.x, l[r10.w+272], 4
142[c0460034_018ac241] ldl.u32 r13.x, l[r10.w+288], 1
143[00000100_00000000] (rpt1)nop
144[c0060027_04c96049] ldg.a.u32 r9.w, g[r9.y+(r9.x<<4)], 4
145[46d01935_2010002c] (ss)(rpt1)shl.b r13.y, (r)r11.x, 16
146[4710002c_2010002c] ashr.b r11.x, r11.x, 16
147[46d00037_2010002e] shl.b r13.w, r11.z, 16
148[47100935_20100035] (rpt1)ashr.b r13.y, (r)r13.y, 16
149[4710002d_2010002d] ashr.b r11.y, r11.y, 16
150[47100037_20100037] ashr.b r13.w, r13.w, 16
151[42100035_002c0035] add.u r13.y, r13.y, r11.x
152[46d00038_2010002f] shl.b r14.x, r11.w, 16
153[4710002e_2010002e] ashr.b r11.z, r11.z, 16
154[46d00039_20100030] shl.b r14.y, r12.x, 16
155[42100035_00360035] add.u r13.y, r13.y, r13.z
156[47100038_20100038] ashr.b r14.x, r14.x, 16
157[4710002f_2010002f] ashr.b r11.w, r11.w, 16
158[47100039_20100039] ashr.b r14.y, r14.y, 16
159[42100035_002d0035] add.u r13.y, r13.y, r11.y
160[46d0003a_20100031] shl.b r14.z, r12.y, 16
161[47100030_20100030] ashr.b r12.x, r12.x, 16
162[46d0003b_20100032] shl.b r14.w, r12.z, 16
163[42100035_00370035] add.u r13.y, r13.y, r13.w
164[4710003a_2010003a] ashr.b r14.z, r14.z, 16
165[47100031_20100031] ashr.b r12.y, r12.y, 16
166[4710003b_2010003b] ashr.b r14.w, r14.w, 16
167[42100035_002e0035] add.u r13.y, r13.y, r11.z
168[46d0003c_20100033] shl.b r15.x, r12.w, 16
169[47100932_20100032] (rpt1)ashr.b r12.z, (r)r12.z, 16
170[42100035_00380035] add.u r13.y, r13.y, r14.x
171[4710003c_2010003c] ashr.b r15.x, r15.x, 16
172[46d00824_20020024] (nop1) shl.b r9.x, r9.x, 2
173[42180835_002f0035] (nop3) add.u r13.y, r13.y, r11.w
174[42180835_00390035] (nop3) add.u r13.y, r13.y, r14.y
175[42180835_00300035] (nop3) add.u r13.y, r13.y, r12.x
176[42180835_003a0035] (nop3) add.u r13.y, r13.y, r14.z
177[42180835_00310035] (nop3) add.u r13.y, r13.y, r12.y
178[42180835_003b0035] (nop3) add.u r13.y, r13.y, r14.w
179[42180835_00320035] (nop3) add.u r13.y, r13.y, r12.z
180[42180835_003c0035] (nop3) add.u r13.y, r13.y, r15.x
181[42100035_00330035] add.u r13.y, r13.y, r12.w
182[46d000d7_200200d6] l182:
182[46d000d7_200200d6] shl.b r53.w, r53.z, 2
183[421000d7_00d700d4] add.u r53.w, r53.x, r53.w
184[4210000a_00d60024] add.u r2.z, r9.x, r53.z
185[421000d6_200100d6] add.u r53.z, r53.z, 1
186[204cc00c_00000000] mov.u32u32 r3.x, 0
187[204cc012_00000000] mov.u32u32 r4.z, 0
188[204cc019_00000000] mov.u32u32 r6.y, 0
189[46d0000b_2002000a] shl.b r2.w, r2.z, 2
190[204cc01f_00000000] mov.u32u32 r7.w, 0
191[204cc002_03030303] mov.u32u32 r0.z, 0x3030303
192[46d01017_200400d7] (ss)shl.b r5.w, r53.w, 4
193[42100011_2001000b] add.u r4.y, r2.w, 1
194[42100018_2002000b] add.u r6.x, r2.w, 2
195[4210001e_2003000b] add.u r7.z, r2.w, 3
196[a0003f0d_00000017] isam.1d (u32)(xyzw)r3.y, r2.w, s#0, t#0
197[429b00f9_200400d6] (nop2) cmps.u.ge p0.y, r53.z, 4
198[c0460036_0485c001] ldl.u32 r13.z, l[r5.w], 4
199[00000000_00000000] nop
200[a0003f13_00000023] isam.1d (u32)(xyzw)r4.w, r4.y, s#0, t#0
201[00000000_00000000] nop
202[a0003f1a_00000031] isam.1d (u32)(xyzw)r6.z, r6.x, s#0, t#0
203[00000000_00000000] nop
204[a0003f20_0000003d] isam.1d (u32)(xyzw)r8.x, r7.z, s#0, t#0
205[5390002b_1025000d] (sy)and.b r10.w, r3.y, c9.y
206[6406842f_00023002] shrm r11.w, 2, r3.y, r0.z
207[4390003a_10250013] and.b r14.z, r4.w, c9.y
208[4390000a_1025001a] and.b r2.z, r6.z, c9.y
209[64068430_00023004] shrm r12.x, 4, r3.y, r0.z
210[6409843b_00023002] shrm r14.w, 2, r4.w, r0.z
211[640d040b_00023002] shrm r2.w, 2, r6.z, r0.z
212[66959001_00016036] (ss)dp2acc.mixed.low r0.y, r13.z, r10.w, r0.y
213[200cc018_00000037] mov.u32u32 r6.x, r13.w
214[669d003f_003f6036] dp2acc.mixed.low r15.w, r13.z, r14.z, r15.w
215[6409843c_00023004] shrm r15.x, 4, r4.w, r0.z
216[6695802b_40016036] dp2acc.mixed.high r10.w, r13.z, r10.w, r0.y
217[200cc001_00000036] mov.u32u32 r0.y, r13.z
218[669d003a_403f6036] dp2acc.mixed.high r14.z, r13.z, r14.z, r15.w
219[43900011_10250020] and.b r4.y, r8.x, c9.y
220[6697802b_002b6018] dp2acc.mixed.low r10.w, r6.x, r11.w, r10.w
221[200cc018_00000037] mov.u32u32 r6.x, r13.w
222[6685003e_003e6001] dp2acc.mixed.low r15.z, r0.y, r2.z, r15.z
223[200cc001_00000036] mov.u32u32 r0.y, r13.z
224[669d803a_003a6037] dp2acc.mixed.low r14.z, r13.w, r14.w, r14.z
225[6697802f_402b6018] dp2acc.mixed.high r11.w, r6.x, r11.w, r10.w
226[c046002b_0485c021] ldl.u32 r10.w, l[r5.w+16], 4
227[6406840d_00023006] shrm r3.y, 6, r3.y, r0.z
228[6685000a_403e6001] dp2acc.mixed.high r2.z, r0.y, r2.z, r15.z
229[669d803b_403a6037] dp2acc.mixed.high r14.w, r13.w, r14.w, r14.z
230[6698002f_002f6038] dp2acc.mixed.low r11.w, r14.x, r12.x, r11.w
231[640d040c_00023004] shrm r3.x, 4, r6.z, r0.z
232[6685800a_000a6037] dp2acc.mixed.low r2.z, r13.w, r2.w, r2.z
233[6688803d_003d6036] dp2acc.mixed.low r15.y, r13.z, r4.y, r15.y
234[66980030_402f6038] dp2acc.mixed.high r12.x, r14.x, r12.x, r11.w
235[669e003b_003b6038] dp2acc.mixed.low r14.w, r14.x, r15.x, r14.w
236[6685800b_400a6037] dp2acc.mixed.high r2.w, r13.w, r2.w, r2.z
237[64100412_00023002] shrm r4.z, 2, r8.x, r0.z
238[66868030_00306039] dp2acc.mixed.low r12.x, r14.y, r3.y, r12.x
239[64098413_00023006] shrm r4.w, 6, r4.w, r0.z
240[6686000b_000b6038] dp2acc.mixed.low r2.w, r14.x, r3.x, r2.w
241[66888036_403d6036] dp2acc.mixed.high r13.z, r13.z, r4.y, r15.y
242[669e003c_403b6038] dp2acc.mixed.high r15.x, r14.x, r15.x, r14.w
243[6686800d_40306039] dp2acc.mixed.high r3.y, r14.y, r3.y, r12.x
244[43900030_1025000e] and.b r12.x, r3.z, c9.y
245[640d041a_00023006] shrm r6.z, 6, r6.z, r0.z
246[6686000c_400b6038] dp2acc.mixed.high r3.x, r14.x, r3.x, r2.w
247[66890036_00366037] dp2acc.mixed.low r13.z, r13.w, r4.z, r13.z
248[6689803c_003c6039] dp2acc.mixed.low r15.x, r14.y, r4.w, r15.x
249[6698100d_000d602b] (ss)dp2acc.mixed.low r3.y, r10.w, r12.x, r3.y
250[668d000c_000c6039] dp2acc.mixed.low r3.x, r14.y, r6.z, r3.x
251[64070433_00023002] shrm r12.w, 2, r3.z, r0.z
252[64100418_00023004] shrm r6.x, 4, r8.x, r0.z
253[200cc00a_0000002b] mov.u32u32 r2.z, r10.w
254[4390003b_10250014] and.b r14.w, r5.x, c9.y
255[66890037_40366037] dp2acc.mixed.high r13.w, r13.w, r4.z, r13.z
256[66898013_403c6039] dp2acc.mixed.high r4.w, r14.y, r4.w, r15.x
257[66980030_400d602b] dp2acc.mixed.high r12.x, r10.w, r12.x, r3.y
258[4390000b_1025001b] and.b r2.w, r6.w, c9.y
259[668d001a_400c6039] dp2acc.mixed.high r6.z, r14.y, r6.z, r3.x
260[668c0037_00376038] dp2acc.mixed.low r13.w, r14.x, r6.x, r13.w
261[669d8013_0013600a] dp2acc.mixed.low r4.w, r2.z, r14.w, r4.w
262[66998030_0030602c] dp2acc.mixed.low r12.x, r11.x, r12.w, r12.x
263[200cc00a_0000002b] mov.u32u32 r2.z, r10.w
264[6685801a_001a602b] dp2acc.mixed.low r6.z, r10.w, r2.w, r6.z
265[64100420_00023006] shrm r8.x, 6, r8.x, r0.z
266[64070436_00023004] shrm r13.z, 4, r3.z, r0.z
267[668c0038_40376038] dp2acc.mixed.high r14.x, r14.x, r6.x, r13.w
268[66998033_4030602c] dp2acc.mixed.high r12.w, r11.x, r12.w, r12.x
269[669d803b_4013600a] dp2acc.mixed.high r14.w, r2.z, r14.w, r4.w
270[640a0437_00023002] shrm r13.w, 2, r5.x, r0.z
271[640d843a_00023002] shrm r14.z, 2, r6.w, r0.z
272[6685800b_401a602b] dp2acc.mixed.high r2.w, r10.w, r2.w, r6.z
273[66900038_00386039] dp2acc.mixed.low r14.x, r14.y, r8.x, r14.x
274[669b0033_0033602d] dp2acc.mixed.low r12.w, r11.y, r13.z, r12.w
275[669b803b_003b602c] dp2acc.mixed.low r14.w, r11.x, r13.w, r14.w
276[669d000b_000b602c] dp2acc.mixed.low r2.w, r11.x, r14.z, r2.w
277[200cc001_0000002e] mov.u32u32 r0.y, r11.z
278[43900012_10250021] and.b r4.z, r8.y, c9.y
279[6407040e_00023006] shrm r3.z, 6, r3.z, r0.z
280[66900039_40386039] dp2acc.mixed.high r14.y, r14.y, r8.x, r14.x
281[669b0036_4033602d] dp2acc.mixed.high r13.z, r11.y, r13.z, r12.w
282[669b8037_403b602c] dp2acc.mixed.high r13.w, r11.x, r13.w, r14.w
283[640a0438_00023004] shrm r14.x, 4, r5.x, r0.z
284[669d003a_400b602c] dp2acc.mixed.high r14.z, r11.x, r14.z, r2.w
285[c046000a_0485c041] ldl.u32 r2.z, l[r5.w+32], 4
286[66890039_0039602b] dp2acc.mixed.low r14.y, r10.w, r4.z, r14.y
287[66870036_00366001] dp2acc.mixed.low r13.z, r0.y, r3.z, r13.z
288[669c0037_0037602d] dp2acc.mixed.low r13.w, r11.y, r14.x, r13.w
289[200cc001_0000002e] mov.u32u32 r0.y, r11.z
290[6410843c_00023002] shrm r15.x, 2, r8.y, r0.z
291[640a0414_00023006] shrm r5.x, 6, r5.x, r0.z
292[6689002b_4039602b] dp2acc.mixed.high r10.w, r10.w, r4.z, r14.y
293[669c0038_4037602d] dp2acc.mixed.high r14.x, r11.y, r14.x, r13.w
294[6687000e_40366001] dp2acc.mixed.high r3.z, r0.y, r3.z, r13.z
295[200cc001_0000002e] mov.u32u32 r0.y, r11.z
296[669e002b_002b602c] dp2acc.mixed.low r10.w, r11.x, r15.x, r10.w
297[6410843d_00023004] shrm r15.y, 4, r8.y, r0.z
298[640a8413_00023002] shrm r4.w, 2, r5.y, r0.z
299[668a0038_00386001] dp2acc.mixed.low r14.x, r0.y, r5.x, r14.x
300[200cc001_0000002e] mov.u32u32 r0.y, r11.z
301[669e002c_402b602c] dp2acc.mixed.high r11.x, r11.x, r15.x, r10.w
302[4390003c_10250015] and.b r15.x, r5.y, c9.y
303[640d843b_00023004] shrm r14.w, 4, r6.w, r0.z
304[668a0014_40386001] dp2acc.mixed.high r5.x, r0.y, r5.x, r14.x
305[200cd001_0000000a] (ss)mov.u32u32 r0.y, r2.z
306[669e802c_002c602d] dp2acc.mixed.low r11.x, r11.y, r15.y, r11.x
307[669d803a_003a602d] dp2acc.mixed.low r14.z, r11.y, r14.w, r14.z
308[640a8418_00023004] shrm r6.x, 4, r5.y, r0.z
309[669e0014_00146001] dp2acc.mixed.low r5.x, r0.y, r15.x, r5.x
310[200cc001_0000000a] mov.u32u32 r0.y, r2.z
311[64108421_00023006] shrm r8.y, 6, r8.y, r0.z
312[640d841b_00023006] shrm r6.w, 6, r6.w, r0.z
313[669d803b_403a602d] dp2acc.mixed.high r14.w, r11.y, r14.w, r14.z
314[669e003c_40146001] dp2acc.mixed.high r15.x, r0.y, r15.x, r5.x
315[669e802d_402c602d] dp2acc.mixed.high r11.y, r11.y, r15.y, r11.x
316[43900031_1025000f] and.b r12.y, r3.w, c9.y
317[668d803b_003b602e] dp2acc.mixed.low r14.w, r11.z, r6.w, r14.w
318[6689803c_003c600b] dp2acc.mixed.low r15.x, r2.w, r4.w, r15.x
319[6690802d_002d602e] dp2acc.mixed.low r11.y, r11.z, r8.y, r11.y
320[43900020_1025001c] and.b r8.x, r7.x, c9.y
321[668d801b_403b602e] dp2acc.mixed.high r6.w, r11.z, r6.w, r14.w
322[66898013_403c600b] dp2acc.mixed.high r4.w, r2.w, r4.w, r15.x
323[6690802e_402d602e] dp2acc.mixed.high r11.z, r11.z, r8.y, r11.y
324[6698800e_000e600a] dp2acc.mixed.low r3.z, r2.z, r12.y, r3.z
325[6690001b_001b600a] dp2acc.mixed.low r6.w, r2.z, r8.x, r6.w
326[668c0013_0013600c] dp2acc.mixed.low r4.w, r3.x, r6.x, r4.w
327[640e0425_00023002] shrm r9.y, 2, r7.x, r0.z
328[64078411_00023002] shrm r4.y, 2, r3.w, r0.z
329[6411042b_00023002] shrm r10.w, 2, r8.z, r0.z
330[668c0018_4013600c] dp2acc.mixed.high r6.x, r3.x, r6.x, r4.w
331[43900013_10250022] and.b r4.w, r8.z, c9.y
332[66988031_400e600a] dp2acc.mixed.high r12.y, r2.z, r12.y, r3.z
333[66900020_401b600a] dp2acc.mixed.high r8.x, r2.z, r8.x, r6.w
334[200cc00e_0000000b] mov.u32u32 r3.z, r2.w
335[6689802e_002e600a] dp2acc.mixed.low r11.z, r2.z, r4.w, r11.z
336[640e0426_00023004] shrm r9.z, 4, r7.x, r0.z
337[66928020_0020600b] dp2acc.mixed.low r8.x, r2.w, r9.y, r8.x
338[66888031_0031600e] dp2acc.mixed.low r12.y, r3.z, r4.y, r12.y
339[6689800a_402e600a] dp2acc.mixed.high r2.z, r2.z, r4.w, r11.z
340[c046002d_0485c061] ldl.u32 r11.y, l[r5.w+48], 4
341[200cc00e_0000000b] mov.u32u32 r3.z, r2.w
342[64078412_00023004] shrm r4.z, 4, r3.w, r0.z
343[6411042c_00023004] shrm r11.x, 4, r8.z, r0.z
344[6695800a_000a600b] dp2acc.mixed.low r2.z, r2.w, r10.w, r2.z
345[66928025_4020600b] dp2acc.mixed.high r9.y, r2.w, r9.y, r8.x
346[66888011_4031600e] dp2acc.mixed.high r4.y, r3.z, r4.y, r12.y
347[640a8415_00023006] shrm r5.y, 6, r5.y, r0.z
348[6695800b_400a600b] dp2acc.mixed.high r2.w, r2.w, r10.w, r2.z
349[66930025_0025600c] dp2acc.mixed.low r9.y, r3.x, r9.z, r9.y
350[66890011_0011600c] dp2acc.mixed.low r4.y, r3.x, r4.z, r4.y
351[640e041c_00023006] shrm r7.x, 6, r7.x, r0.z
352[6696000b_000b600c] dp2acc.mixed.low r2.w, r3.x, r11.x, r2.w
353[6407840f_00023006] shrm r3.w, 6, r3.w, r0.z
354[64110422_00023006] shrm r8.z, 6, r8.z, r0.z
355[66930026_4025600c] dp2acc.mixed.high r9.z, r3.x, r9.z, r9.y
356[66890012_4011600c] dp2acc.mixed.high r4.z, r3.x, r4.z, r4.y
357[6696000c_400b600c] dp2acc.mixed.high r3.x, r3.x, r11.x, r2.w
358[668a8018_0018600d] dp2acc.mixed.low r6.x, r3.y, r5.y, r6.x
359[668e0026_0026600d] dp2acc.mixed.low r9.z, r3.y, r7.x, r9.z
360[66878012_0012600d] dp2acc.mixed.low r4.z, r3.y, r3.w, r4.z
361[6691000c_000c600d] dp2acc.mixed.low r3.x, r3.y, r8.z, r3.x
362[43900032_10250010] and.b r12.z, r4.x, c9.y
363[43900014_10250023] and.b r5.x, r8.w, c9.y
364[4390003d_10250016] and.b r15.y, r5.z, c9.y
365[43900021_1025001d] and.b r8.y, r7.y, c9.y
366[200cd00a_0000002d] (ss)mov.u32u32 r2.z, r11.y
367[668a8015_4018600d] dp2acc.mixed.high r5.y, r3.y, r5.y, r6.x
368[668e001c_4026600d] dp2acc.mixed.high r7.x, r3.y, r7.x, r9.z
369[6687800f_4012600d] dp2acc.mixed.high r3.w, r3.y, r3.w, r4.z
370[6691000d_400c600d] dp2acc.mixed.high r3.y, r3.y, r8.z, r3.x
371[669e8015_0015600a] dp2acc.mixed.low r5.y, r2.z, r15.y, r5.y
372[6690801c_001c602d] dp2acc.mixed.low r7.x, r11.y, r8.y, r7.x
373[6699000f_000f602d] dp2acc.mixed.low r3.w, r11.y, r12.z, r3.w
374[668a000d_000d602d] dp2acc.mixed.low r3.y, r11.y, r5.x, r3.y
375[200cc00a_0000002d] mov.u32u32 r2.z, r11.y
376[640b0436_00023002] shrm r13.z, 2, r5.z, r0.z
377[640e8438_00023002] shrm r14.x, 2, r7.y, r0.z
378[6411843a_00023002] shrm r14.z, 2, r8.w, r0.z
379[64080431_00023002] shrm r12.y, 2, r4.x, r0.z
380[66908021_401c602d] dp2acc.mixed.high r8.y, r11.y, r8.y, r7.x
381[66990032_400f602d] dp2acc.mixed.high r12.z, r11.y, r12.z, r3.w
382[669e803d_4015600a] dp2acc.mixed.high r15.y, r2.z, r15.y, r5.y
383[668a002d_400d602d] dp2acc.mixed.high r11.y, r11.y, r5.x, r3.y
384[669c0021_0021602e] dp2acc.mixed.low r8.y, r11.z, r14.x, r8.y
385[66988032_0032602e] dp2acc.mixed.low r12.z, r11.z, r12.y, r12.z
386[669b003d_003d602e] dp2acc.mixed.low r15.y, r11.z, r13.z, r15.y
387[669d002d_002d602e] dp2acc.mixed.low r11.y, r11.z, r14.z, r11.y
388[64080433_00023004] shrm r12.w, 4, r4.x, r0.z
389[640e8439_00023004] shrm r14.y, 4, r7.y, r0.z
390[640b0437_00023004] shrm r13.w, 4, r5.z, r0.z
391[6411843b_00023004] shrm r14.w, 4, r8.w, r0.z
392[200cc00a_0000002f] mov.u32u32 r2.z, r11.w
393[669c0038_4021602e] dp2acc.mixed.high r14.x, r11.z, r14.x, r8.y
394[66988031_4032602e] dp2acc.mixed.high r12.y, r11.z, r12.y, r12.z
395[669b0036_403d602e] dp2acc.mixed.high r13.z, r11.z, r13.z, r15.y
396[669d002e_402d602e] dp2acc.mixed.high r11.z, r11.z, r14.z, r11.y
397[669c8038_0038602f] dp2acc.mixed.low r14.x, r11.w, r14.y, r14.x
398[66998031_0031600a] dp2acc.mixed.low r12.y, r2.z, r12.w, r12.y
399[669b8036_0036602f] dp2acc.mixed.low r13.z, r11.w, r13.w, r13.z
400[669d802e_002e602f] dp2acc.mixed.low r11.z, r11.w, r14.w, r11.z
401[200cc00a_0000002f] mov.u32u32 r2.z, r11.w
402[64080410_00023006] shrm r4.x, 6, r4.x, r0.z
403[640e841d_00023006] shrm r7.y, 6, r7.y, r0.z
404[640b0416_00023006] shrm r5.z, 6, r5.z, r0.z
405[64118423_00023006] shrm r8.w, 6, r8.w, r0.z
406[669c8039_4038602f] dp2acc.mixed.high r14.y, r11.w, r14.y, r14.x
407[669b8037_4036602f] dp2acc.mixed.high r13.w, r11.w, r13.w, r13.z
408[66998033_4031600a] dp2acc.mixed.high r12.w, r2.z, r12.w, r12.y
409[669d802f_402e602f] dp2acc.mixed.high r11.w, r11.w, r14.w, r11.z
410[668e8039_00396030] dp2acc.mixed.low r14.y, r12.x, r7.y, r14.y
411[668b0037_00376030] dp2acc.mixed.low r13.w, r12.x, r5.z, r13.w
412[66880033_00336030] dp2acc.mixed.low r12.w, r12.x, r4.x, r12.w
413[6691802f_002f6030] dp2acc.mixed.low r11.w, r12.x, r8.w, r11.w
414[668e803e_40396030] dp2acc.mixed.high r15.z, r12.x, r7.y, r14.y
415[668b003f_40376030] dp2acc.mixed.high r15.w, r12.x, r5.z, r13.w
416[66880001_40336030] dp2acc.mixed.high r0.y, r12.x, r4.x, r12.w
417[6691803d_402f6030] dp2acc.mixed.high r15.y, r12.x, r8.w, r11.w
418[00a00000_00000002] br p0.y, #l420
419[01000000_ffffff13] jump #l182
420[421000c8_200100c8] l420:
420[421000c8_200100c8] add.u r50.x, r50.x, 1
421[4250003e_0035003e] sub.u r15.z, r15.z, r13.y
422[4250003f_0035003f] sub.u r15.w, r15.w, r13.y
423[42500001_00350001] sub.u r0.y, r0.y, r13.y
424[4250003d_0035003d] sub.u r15.y, r15.y, r13.y
425[40700b27_00340027] (rpt3)mul.f r9.w, (r)r9.w, r13.x
426[2014403e_0000003e] cov.s32f32 r15.z, r15.z
427[2014403f_0000003f] cov.s32f32 r15.w, r15.w
428[20144001_00000001] cov.s32f32 r0.y, r0.y
429[2014403d_0000003d] cov.s32f32 r15.y, r15.y
430[63948007_0007003e] mad.f32 r1.w, r15.z, r10.y, r1.w
431[63940008_0008003f] mad.f32 r2.x, r15.w, r10.x, r2.x
432[63938009_00090001] mad.f32 r2.y, r0.y, r9.w, r2.y
433[63950006_0006003d] mad.f32 r1.z, r15.y, r10.z, r1.z
434[01000000_fffffebd] jump #l111
435[4a1000c4_201000c4] l435:
435[4a1000c4_201000c4] (jp)add.u r49.x, r49.x, 16
436[01000000_fffffe5d] jump #l17
437[06820000_00000000] l437:
437[06820000_00000000] predt
438[202cc03c_00000004] mov.u32u32 r15.x, c1.x
439[202cc03d_00000005] mov.u32u32 r15.y, c1.y
440[00000500_00000000] (rpt5)nop
441[c0d67904_01802012] stg.a.u32 g[r15.x+(r1.x<<4)], r2.y, 1
442[07820000_00000000] prede
443[00000600_00000000] (rpt6)nop
444[42100000_20010005] add.u r0.x, r1.y, 1
445[42100001_20020005] add.u r0.y, r1.y, 2
446[42100802_20030005] (nop1) add.u r0.z, r1.y, 3
447[43100a00_00050000] (rpt2)max.u r0.x, (r)r0.x, r1.y
448[00000000_00000000] nop
449[429808f8_10080000] (nop3) cmps.u.lt p0.x, r0.x, c2.x
450[00000200_00000000] (rpt2)nop
451[06820000_00000000] predt
452[202cd009_00000004] (ss)mov.u32u32 r2.y, c1.x
453[202cc00a_00000005] mov.u32u32 r2.z, c1.y
454[00000500_00000000] (rpt5)nop
455[c0d61304_01802210] stg.a.u32 g[r2.y+(((r1.x<<2)+1)<<2)], r2.x, 1
456[07820000_00000000] prede
457[00000600_00000000] (rpt6)nop
458[429808f8_10080001] (nop3) cmps.u.lt p0.x, r0.y, c2.x
459[00000200_00000000] (rpt2)nop
460[06820000_00000000] predt
461[202cc00b_00000004] mov.u32u32 r2.w, c1.x
462[202cc00c_00000005] mov.u32u32 r3.x, c1.y
463[00000500_00000000] (rpt5)nop
464[c0d61704_0180240e] stg.a.u32 g[r2.w+(((r1.x<<2)+2)<<2)], r1.w, 1
465[07820000_00000000] prede
466[00000600_00000000] (rpt6)nop
467[429808f8_10080002] (nop3) cmps.u.lt p0.x, r0.z, c2.x
468[00000200_00000000] (rpt2)nop
469[06820000_00000000] predt
470[202cc00d_00000004] mov.u32u32 r3.y, c1.x
471[202cc00e_00000005] mov.u32u32 r3.z, c1.y
472[00000500_00000000] (rpt5)nop
473[c0d61b04_0180260c] stg.a.u32 g[r3.y+(((r1.x<<2)+3)<<2)], r1.z, 1
474[07820000_00000000] prede
475[00000600_00000000] (rpt6)nop
476[03000000_00000000] end
477[00000000_00000000] nop
478[00000000_00000000] nop
479[00000000_00000000] nop
480[00000000_00000000] nop
481[00000000_00000000] nop
482[00000000_00000000] nop
483[00000000_00000000] nop
484[00000000_00000000] nop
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
