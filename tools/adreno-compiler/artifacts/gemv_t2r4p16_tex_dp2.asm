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
 20[00a00000_000001a3] br p0.y, #l439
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
115[00906020_00000142] brao !p0.x, !p0.y, #l437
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
135[204cc040_00000000] mov.u32u32 r16.x, 0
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
184[42100042_00d60024] add.u r16.z, r9.x, r53.z
185[421000d6_200100d6] add.u r53.z, r53.z, 1
186[204cc044_00000000] mov.u32u32 r17.x, 0
187[204cc04a_00000000] mov.u32u32 r18.z, 0
188[204cc051_00000000] mov.u32u32 r20.y, 0
189[46d00043_20020042] shl.b r16.w, r16.z, 2
190[204cc057_00000000] mov.u32u32 r21.w, 0
191[204cc041_03030303] mov.u32u32 r16.y, 0x3030303
192[46d0104f_200400d7] (ss)shl.b r19.w, r53.w, 4
193[42100049_20010043] add.u r18.y, r16.w, 1
194[42100050_20020043] add.u r20.x, r16.w, 2
195[42100056_20030043] add.u r21.z, r16.w, 3
196[a0003f45_00000087] isam.1d (u32)(xyzw)r17.y, r16.w, s#0, t#0
197[429b00f9_200400d6] (nop2) cmps.u.ge p0.y, r53.z, 4
198[c0460062_0493c001] ldl.u32 r24.z, l[r19.w], 4
199[c0460078_0493c021] ldl.u32 r30.x, l[r19.w+16], 4
200[c046000c_0493c041] ldl.u32 r3.x, l[r19.w+32], 4
201[c0460018_0493c061] ldl.u32 r6.x, l[r19.w+48], 4
202[00000000_00000000] nop
203[a0003f4b_00000093] isam.1d (u32)(xyzw)r18.w, r18.y, s#0, t#0
204[00000000_00000000] nop
205[a0003f52_000000a1] isam.1d (u32)(xyzw)r20.z, r20.x, s#0, t#0
206[00000000_00000000] nop
207[a0003f58_000000ad] isam.1d (u32)(xyzw)r22.x, r21.z, s#0, t#0
208[5390005c_10250045] (sy)and.b r23.x, r17.y, c9.y
209[64228460_00413002] shrm r24.x, 2, r17.y, r16.y
210[43900066_1025004b] and.b r25.z, r18.w, c9.y
211[4390006c_10250052] and.b r27.x, r20.z, c9.y
212[43900072_10250058] and.b r28.z, r22.x, c9.y
213[64228461_00413004] shrm r24.y, 4, r17.y, r16.y
214[6425846a_00413002] shrm r26.z, 2, r18.w, r16.y
215[200cd001_00000062] (ss)mov.u32u32 r0.y, r24.z
216[66b3003f_003f6062] dp2acc.mixed.low r15.w, r24.z, r25.z, r15.w
217[66b9003d_003d6062] dp2acc.mixed.low r15.y, r24.z, r28.z, r15.y
218[64290470_00413002] shrm r28.x, 2, r20.z, r16.y
219[66ae0040_00406001] dp2acc.mixed.low r16.x, r0.y, r23.x, r16.x
220[200cc001_00000062] mov.u32u32 r0.y, r24.z
221[642c0476_00413002] shrm r29.z, 2, r22.x, r16.y
222[66b30066_403f6062] dp2acc.mixed.high r25.z, r24.z, r25.z, r15.w
223[200cc002_00000065] mov.u32u32 r0.z, r25.y
224[66ae005c_40406001] dp2acc.mixed.high r23.x, r0.y, r23.x, r16.x
225[200cc001_00000062] mov.u32u32 r0.y, r24.z
226[66b50066_00666063] dp2acc.mixed.low r25.z, r24.w, r26.z, r25.z
227[6425846b_00413004] shrm r26.w, 4, r18.w, r16.y
228[66b0005c_005c6063] dp2acc.mixed.low r23.x, r24.w, r24.x, r23.x
229[66b6003e_003e6001] dp2acc.mixed.low r15.z, r0.y, r27.x, r15.z
230[200cc001_00000062] mov.u32u32 r0.y, r24.z
231[66b90062_403d6062] dp2acc.mixed.high r24.z, r24.z, r28.z, r15.y
232[66b00060_405c6063] dp2acc.mixed.high r24.x, r24.w, r24.x, r23.x
233[64290471_00413004] shrm r28.y, 4, r20.z, r16.y
234[66b6006c_403e6001] dp2acc.mixed.high r27.x, r0.y, r27.x, r15.z
235[66bb0062_00626063] dp2acc.mixed.low r24.z, r24.w, r29.z, r24.z
236[66b08060_00606064] dp2acc.mixed.low r24.x, r25.x, r24.y, r24.x
237[642c0477_00413004] shrm r29.w, 4, r22.x, r16.y
238[66b8006c_006c6063] dp2acc.mixed.low r27.x, r24.w, r28.x, r27.x
239[64228445_00413006] shrm r17.y, 6, r17.y, r16.y
240[66b5006a_40666063] dp2acc.mixed.high r26.z, r24.w, r26.z, r25.z
241[66b08061_40606064] dp2acc.mixed.high r24.y, r25.x, r24.y, r24.x
242[66b80070_406c6063] dp2acc.mixed.high r28.x, r24.w, r28.x, r27.x
243[66bb0063_40626063] dp2acc.mixed.high r24.w, r24.w, r29.z, r24.z
244[66b5806a_006a6064] dp2acc.mixed.low r26.z, r25.x, r26.w, r26.z
245[66a28061_00616002] dp2acc.mixed.low r24.y, r0.z, r17.y, r24.y
246[66b88070_00706064] dp2acc.mixed.low r28.x, r25.x, r28.y, r28.x
247[66bb8063_00636064] dp2acc.mixed.low r24.w, r25.x, r29.w, r24.w
248[200cc002_00000065] mov.u32u32 r0.z, r25.y
249[4390005d_10250046] and.b r23.y, r17.z, c9.y
250[6425844b_00413006] shrm r18.w, 6, r18.w, r16.y
251[64290452_00413006] shrm r20.z, 6, r20.z, r16.y
252[642c0458_00413006] shrm r22.x, 6, r22.x, r16.y
253[66b5806b_406a6064] dp2acc.mixed.high r26.w, r25.x, r26.w, r26.z
254[66b88071_40706064] dp2acc.mixed.high r28.y, r25.x, r28.y, r28.x
255[66a28045_40616002] dp2acc.mixed.high r17.y, r0.z, r17.y, r24.y
256[66bb8064_40636064] dp2acc.mixed.high r25.x, r25.x, r29.w, r24.w
257[200cc002_00000065] mov.u32u32 r0.z, r25.y
258[66a90071_00716065] dp2acc.mixed.low r28.y, r25.y, r20.z, r28.y
259[66ae8045_00456078] dp2acc.mixed.low r17.y, r30.x, r23.y, r17.y
260[66ac0064_00646065] dp2acc.mixed.low r25.x, r25.y, r22.x, r25.x
261[66a5806b_006b6002] dp2acc.mixed.low r26.w, r0.z, r18.w, r26.w
262[200cc002_00000065] mov.u32u32 r0.z, r25.y
263[6423047c_00413002] shrm r31.x, 2, r17.z, r16.y
264[43900067_1025004c] and.b r25.w, r19.x, c9.y
265[4390006d_10250053] and.b r27.y, r20.w, c9.y
266[43900073_10250059] and.b r28.w, r22.y, c9.y
267[66a90052_40716065] dp2acc.mixed.high r20.z, r25.y, r20.z, r28.y
268[66ae805d_40456078] dp2acc.mixed.high r23.y, r30.x, r23.y, r17.y
269[66a5804b_406b6002] dp2acc.mixed.high r18.w, r0.z, r18.w, r26.w
270[66ac0065_40646065] dp2acc.mixed.high r25.y, r25.y, r22.x, r25.x
271[66b68052_00526078] dp2acc.mixed.low r20.z, r30.x, r27.y, r20.z
272[66be005d_005d6079] dp2acc.mixed.low r23.y, r30.y, r31.x, r23.y
273[66b3804b_004b6078] dp2acc.mixed.low r18.w, r30.x, r25.w, r18.w
274[66b98065_00656078] dp2acc.mixed.low r25.y, r30.x, r28.w, r25.y
275[6423047d_00413004] shrm r31.y, 4, r17.z, r16.y
276[6426047e_00413002] shrm r31.z, 2, r19.x, r16.y
277[642c840a_00413002] shrm r2.z, 2, r22.y, r16.y
278[64298401_00413002] shrm r0.y, 2, r20.w, r16.y
279[200cc002_00000079] mov.u32u32 r0.z, r30.y
280[66b6806d_40526078] dp2acc.mixed.high r27.y, r30.x, r27.y, r20.z
281[66be007c_405d6079] dp2acc.mixed.high r31.x, r30.y, r31.x, r23.y
282[66b38067_404b6078] dp2acc.mixed.high r25.w, r30.x, r25.w, r18.w
283[66b98078_40656078] dp2acc.mixed.high r30.x, r30.x, r28.w, r25.y
284[6680806d_006d6002] dp2acc.mixed.low r27.y, r0.z, r0.y, r27.y
285[66be807c_007c607a] dp2acc.mixed.low r31.x, r30.z, r31.y, r31.x
286[66bf0067_00676079] dp2acc.mixed.low r25.w, r30.y, r31.z, r25.w
287[66850078_00786079] dp2acc.mixed.low r30.x, r30.y, r2.z, r30.x
288[200cc002_00000079] mov.u32u32 r0.z, r30.y
289[6426047f_00413004] shrm r31.w, 4, r19.x, r16.y
290[642c840b_00413004] shrm r2.w, 4, r22.y, r16.y
291[64230446_00413006] shrm r17.z, 6, r17.z, r16.y
292[66be807d_407c607a] dp2acc.mixed.high r31.y, r30.z, r31.y, r31.x
293[66bf007e_40676079] dp2acc.mixed.high r31.z, r30.y, r31.z, r25.w
294[66808001_406d6002] dp2acc.mixed.high r0.y, r0.z, r0.y, r27.y
295[66850079_40786079] dp2acc.mixed.high r30.y, r30.y, r2.z, r30.x
296[64298402_00413004] shrm r0.z, 4, r20.w, r16.y
297[66a3007d_007d607b] dp2acc.mixed.low r31.y, r30.w, r17.z, r31.y
298[66bf807e_007e607a] dp2acc.mixed.low r31.z, r30.z, r31.w, r31.z
299[66858079_0079607a] dp2acc.mixed.low r30.y, r30.z, r2.w, r30.y
300[66810001_0001607a] dp2acc.mixed.low r0.y, r30.z, r0.z, r0.y
301[4390005e_10250047] and.b r23.z, r17.w, c9.y
302[6426044c_00413006] shrm r19.x, 6, r19.x, r16.y
303[642c8459_00413006] shrm r22.y, 6, r22.y, r16.y
304[64298453_00413006] shrm r20.w, 6, r20.w, r16.y
305[66a30046_407d607b] dp2acc.mixed.high r17.z, r30.w, r17.z, r31.y
306[66bf807f_407e607a] dp2acc.mixed.high r31.w, r30.z, r31.w, r31.z
307[66810002_4001607a] dp2acc.mixed.high r0.z, r30.z, r0.z, r0.y
308[6685807a_4079607a] dp2acc.mixed.high r30.z, r30.z, r2.w, r30.y
309[200cc001_0000000c] mov.u32u32 r0.y, r3.x
310[66a6007f_007f607b] dp2acc.mixed.low r31.w, r30.w, r19.x, r31.w
311[66a98002_0002607b] dp2acc.mixed.low r0.z, r30.w, r20.w, r0.z
312[66ac807a_007a607b] dp2acc.mixed.low r30.z, r30.w, r22.y, r30.z
313[66af0046_00466001] dp2acc.mixed.low r17.z, r0.y, r23.z, r17.z
314[200cc001_0000000c] mov.u32u32 r0.y, r3.x
315[64238410_00413002] shrm r4.x, 2, r17.w, r16.y
316[43900068_1025004d] and.b r26.x, r19.y, c9.y
317[4390006e_10250054] and.b r27.z, r21.x, c9.y
318[43900074_1025005a] and.b r29.x, r22.z, c9.y
319[66a6004c_407f607b] dp2acc.mixed.high r19.x, r30.w, r19.x, r31.w
320[66a98053_4002607b] dp2acc.mixed.high r20.w, r30.w, r20.w, r0.z
321[66af005e_40466001] dp2acc.mixed.high r23.z, r0.y, r23.z, r17.z
322[66ac807b_407a607b] dp2acc.mixed.high r30.w, r30.w, r22.y, r30.z
323[200cc001_0000000c] mov.u32u32 r0.y, r3.x
324[66b70053_0053600c] dp2acc.mixed.low r20.w, r3.x, r27.z, r20.w
325[6688005e_005e600d] dp2acc.mixed.low r23.z, r3.y, r4.x, r23.z
326[66ba007b_007b600c] dp2acc.mixed.low r30.w, r3.x, r29.x, r30.w
327[66b4004c_004c6001] dp2acc.mixed.low r19.x, r0.y, r26.x, r19.x
328[200cc001_0000000c] mov.u32u32 r0.y, r3.x
329[64238411_00413004] shrm r4.y, 4, r17.w, r16.y
330[64268412_00413002] shrm r4.z, 2, r19.y, r16.y
331[642a0414_00413002] shrm r5.x, 2, r21.x, r16.y
332[642d0416_00413002] shrm r5.z, 2, r22.z, r16.y
333[66b7006e_4053600c] dp2acc.mixed.high r27.z, r3.x, r27.z, r20.w
334[66880010_405e600d] dp2acc.mixed.high r4.x, r3.y, r4.x, r23.z
335[66b40068_404c6001] dp2acc.mixed.high r26.x, r0.y, r26.x, r19.x
336[66ba000c_407b600c] dp2acc.mixed.high r3.x, r3.x, r29.x, r30.w
337[668a006e_006e600d] dp2acc.mixed.low r27.z, r3.y, r5.x, r27.z
338[66888010_0010600e] dp2acc.mixed.low r4.x, r3.z, r4.y, r4.x
339[66890068_0068600d] dp2acc.mixed.low r26.x, r3.y, r4.z, r26.x
340[668b000c_000c600d] dp2acc.mixed.low r3.x, r3.y, r5.z, r3.x
341[64268413_00413004] shrm r4.w, 4, r19.y, r16.y
342[642a0415_00413004] shrm r5.y, 4, r21.x, r16.y
343[642d0417_00413004] shrm r5.w, 4, r22.z, r16.y
344[200cc002_0000000f] mov.u32u32 r0.z, r3.w
345[64238447_00413006] shrm r17.w, 6, r17.w, r16.y
346[668a0014_406e600d] dp2acc.mixed.high r5.x, r3.y, r5.x, r27.z
347[66888011_4010600e] dp2acc.mixed.high r4.y, r3.z, r4.y, r4.x
348[66890012_4068600d] dp2acc.mixed.high r4.z, r3.y, r4.z, r26.x
349[668b000d_400c600d] dp2acc.mixed.high r3.y, r3.y, r5.z, r3.x
350[668a8014_0014600e] dp2acc.mixed.low r5.x, r3.z, r5.y, r5.x
351[66a38011_00116002] dp2acc.mixed.low r4.y, r0.z, r17.w, r4.y
352[66898012_0012600e] dp2acc.mixed.low r4.z, r3.z, r4.w, r4.z
353[668b800d_000d600e] dp2acc.mixed.low r3.y, r3.z, r5.w, r3.y
354[200cc002_0000000f] mov.u32u32 r0.z, r3.w
355[6426844d_00413006] shrm r19.y, 6, r19.y, r16.y
356[642a0454_00413006] shrm r21.x, 6, r21.x, r16.y
357[642d045a_00413006] shrm r22.z, 6, r22.z, r16.y
358[668a8015_4014600e] dp2acc.mixed.high r5.y, r3.z, r5.y, r5.x
359[66898013_4012600e] dp2acc.mixed.high r4.w, r3.z, r4.w, r4.z
360[66a38047_40116002] dp2acc.mixed.high r17.w, r0.z, r17.w, r4.y
361[668b800e_400d600e] dp2acc.mixed.high r3.z, r3.z, r5.w, r3.y
362[200cc002_0000000f] mov.u32u32 r0.z, r3.w
363[66aa0015_0015600f] dp2acc.mixed.low r5.y, r3.w, r21.x, r5.y
364[4390005f_10250048] and.b r23.w, r18.x, c9.y
365[66ad000e_000e600f] dp2acc.mixed.low r3.z, r3.w, r22.z, r3.z
366[66a68013_00136002] dp2acc.mixed.low r4.w, r0.z, r19.y, r4.w
367[200cc002_0000000f] mov.u32u32 r0.z, r3.w
368[43900069_1025004e] and.b r26.y, r19.z, c9.y
369[4390006f_10250055] and.b r27.w, r21.y, c9.y
370[43900075_1025005b] and.b r29.y, r22.w, c9.y
371[66aa0054_4015600f] dp2acc.mixed.high r21.x, r3.w, r21.x, r5.y
372[66a6804d_40136002] dp2acc.mixed.high r19.y, r0.z, r19.y, r4.w
373[66ad000f_400e600f] dp2acc.mixed.high r3.w, r3.w, r22.z, r3.z
374[66af8047_00476018] dp2acc.mixed.low r17.w, r6.x, r23.w, r17.w
375[66b78054_00546018] dp2acc.mixed.low r21.x, r6.x, r27.w, r21.x
376[66b4804d_004d6018] dp2acc.mixed.low r19.y, r6.x, r26.y, r19.y
377[66ba800f_000f6018] dp2acc.mixed.low r3.w, r6.x, r29.y, r3.w
378[6424041c_00413002] shrm r7.x, 2, r18.x, r16.y
379[6427041e_00413002] shrm r7.z, 2, r19.z, r16.y
380[642a8420_00413002] shrm r8.x, 2, r21.y, r16.y
381[642d8422_00413002] shrm r8.z, 2, r22.w, r16.y
382[66af805f_40476018] dp2acc.mixed.high r23.w, r6.x, r23.w, r17.w
383[66b7806f_40546018] dp2acc.mixed.high r27.w, r6.x, r27.w, r21.x
384[66b48069_404d6018] dp2acc.mixed.high r26.y, r6.x, r26.y, r19.y
385[66ba8018_400f6018] dp2acc.mixed.high r6.x, r6.x, r29.y, r3.w
386[668e005f_005f6019] dp2acc.mixed.low r23.w, r6.y, r7.x, r23.w
387[6690006f_006f6019] dp2acc.mixed.low r27.w, r6.y, r8.x, r27.w
388[668f0069_00696019] dp2acc.mixed.low r26.y, r6.y, r7.z, r26.y
389[66910018_00186019] dp2acc.mixed.low r6.x, r6.y, r8.z, r6.x
390[6424041d_00413004] shrm r7.y, 4, r18.x, r16.y
391[6427041f_00413004] shrm r7.w, 4, r19.z, r16.y
392[642a8421_00413004] shrm r8.y, 4, r21.y, r16.y
393[642d8423_00413004] shrm r8.w, 4, r22.w, r16.y
394[668e001c_405f6019] dp2acc.mixed.high r7.x, r6.y, r7.x, r23.w
395[66900020_406f6019] dp2acc.mixed.high r8.x, r6.y, r8.x, r27.w
396[668f001e_40696019] dp2acc.mixed.high r7.z, r6.y, r7.z, r26.y
397[66910019_40186019] dp2acc.mixed.high r6.y, r6.y, r8.z, r6.x
398[668e801c_001c601a] dp2acc.mixed.low r7.x, r6.z, r7.y, r7.x
399[66908020_0020601a] dp2acc.mixed.low r8.x, r6.z, r8.y, r8.x
400[668f801e_001e601a] dp2acc.mixed.low r7.z, r6.z, r7.w, r7.z
401[66918019_0019601a] dp2acc.mixed.low r6.y, r6.z, r8.w, r6.y
402[200cc002_0000001b] mov.u32u32 r0.z, r6.w
403[64240448_00413006] shrm r18.x, 6, r18.x, r16.y
404[6427044e_00413006] shrm r19.z, 6, r19.z, r16.y
405[642a8455_00413006] shrm r21.y, 6, r21.y, r16.y
406[642d845b_00413006] shrm r22.w, 6, r22.w, r16.y
407[668e801d_401c601a] dp2acc.mixed.high r7.y, r6.z, r7.y, r7.x
408[66908021_4020601a] dp2acc.mixed.high r8.y, r6.z, r8.y, r8.x
409[668f801f_401e601a] dp2acc.mixed.high r7.w, r6.z, r7.w, r7.z
410[6691801a_4019601a] dp2acc.mixed.high r6.z, r6.z, r8.w, r6.y
411[66a4001d_001d601b] dp2acc.mixed.low r7.y, r6.w, r18.x, r7.y
412[66aa8021_00216002] dp2acc.mixed.low r8.y, r0.z, r21.y, r8.y
413[66a7001f_001f601b] dp2acc.mixed.low r7.w, r6.w, r19.z, r7.w
414[66ad801a_001a601b] dp2acc.mixed.low r6.z, r6.w, r22.w, r6.z
415[200cc002_0000001b] mov.u32u32 r0.z, r6.w
416[66a40040_401d601b] dp2acc.mixed.high r16.x, r6.w, r18.x, r7.y
417[66a7003f_401f601b] dp2acc.mixed.high r15.w, r6.w, r19.z, r7.w
418[66ad803d_401a601b] dp2acc.mixed.high r15.y, r6.w, r22.w, r6.z
419[66aa803e_40216002] dp2acc.mixed.high r15.z, r0.z, r21.y, r8.y
420[00a00000_00000002] br p0.y, #l422
421[01000000_ffffff11] jump #l182
422[421000c8_200100c8] l422:
422[421000c8_200100c8] add.u r50.x, r50.x, 1
423[42500040_00350040] sub.u r16.x, r16.x, r13.y
424[4250003f_0035003f] sub.u r15.w, r15.w, r13.y
425[4250003d_0035003d] sub.u r15.y, r15.y, r13.y
426[4250003e_0035003e] sub.u r15.z, r15.z, r13.y
427[40700b27_00340027] (rpt3)mul.f r9.w, (r)r9.w, r13.x
428[20144040_00000040] cov.s32f32 r16.x, r16.x
429[2014403f_0000003f] cov.s32f32 r15.w, r15.w
430[2014403d_0000003d] cov.s32f32 r15.y, r15.y
431[2014403e_0000003e] cov.s32f32 r15.z, r15.z
432[63938009_00090040] mad.f32 r2.y, r16.x, r9.w, r2.y
433[63940008_0008003f] mad.f32 r2.x, r15.w, r10.x, r2.x
434[63950006_0006003d] mad.f32 r1.z, r15.y, r10.z, r1.z
435[63948007_0007003e] mad.f32 r1.w, r15.z, r10.y, r1.w
436[01000000_fffffebb] jump #l111
437[4a1000c4_201000c4] l437:
437[4a1000c4_201000c4] (jp)add.u r49.x, r49.x, 16
438[01000000_fffffe5b] jump #l17
439[06820000_00000000] l439:
439[06820000_00000000] predt
440[202cc024_00000004] mov.u32u32 r9.x, c1.x
441[202cc025_00000005] mov.u32u32 r9.y, c1.y
442[00000500_00000000] (rpt5)nop
443[c0d64904_01802012] stg.a.u32 g[r9.x+(r1.x<<4)], r2.y, 1
444[07820000_00000000] prede
445[00000600_00000000] (rpt6)nop
446[42100026_20010005] add.u r9.z, r1.y, 1
447[42100027_20020005] add.u r9.w, r1.y, 2
448[42100828_20030005] (nop1) add.u r10.x, r1.y, 3
449[43100a26_00050026] (rpt2)max.u r9.z, (r)r9.z, r1.y
450[00000000_00000000] nop
451[429808f8_10080026] (nop3) cmps.u.lt p0.x, r9.z, c2.x
452[00000200_00000000] (rpt2)nop
453[06820000_00000000] predt
454[202cc029_00000004] mov.u32u32 r10.y, c1.x
455[202cc02a_00000005] mov.u32u32 r10.z, c1.y
456[00000500_00000000] (rpt5)nop
457[c0d65304_01802210] stg.a.u32 g[r10.y+(((r1.x<<2)+1)<<2)], r2.x, 1
458[07820000_00000000] prede
459[00000600_00000000] (rpt6)nop
460[429808f8_10080027] (nop3) cmps.u.lt p0.x, r9.w, c2.x
461[00000200_00000000] (rpt2)nop
462[06820000_00000000] predt
463[202cc02b_00000004] mov.u32u32 r10.w, c1.x
464[202cc02c_00000005] mov.u32u32 r11.x, c1.y
465[00000500_00000000] (rpt5)nop
466[c0d65704_0180240e] stg.a.u32 g[r10.w+(((r1.x<<2)+2)<<2)], r1.w, 1
467[07820000_00000000] prede
468[00000600_00000000] (rpt6)nop
469[429808f8_10080028] (nop3) cmps.u.lt p0.x, r10.x, c2.x
470[00000200_00000000] (rpt2)nop
471[06820000_00000000] predt
472[202cc02d_00000004] mov.u32u32 r11.y, c1.x
473[202cc02e_00000005] mov.u32u32 r11.z, c1.y
474[00000500_00000000] (rpt5)nop
475[c0d65b04_0180260c] stg.a.u32 g[r11.y+(((r1.x<<2)+3)<<2)], r1.z, 1
476[07820000_00000000] prede
477[00000600_00000000] (rpt6)nop
478[03000000_00000000] end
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
