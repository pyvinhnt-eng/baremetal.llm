  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[46f000c3_20021009] shr.b r48.w, c2.y, 2
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[204cc0c4_00000000] mov.u32u32 r49.x, 0
  8[20244003_00000008] mov.f32f32 r0.w, c2.x
  9[204cc004_00000000] mov.u32u32 r1.x, 0
 10[204cc007_00000000] mov.u32u32 r1.w, 0
 11[204cc00a_00000000] mov.u32u32 r2.z, 0
 12[204cc009_00000000] mov.u32u32 r2.y, 0
 13[204cc008_00000000] mov.u32u32 r2.x, 0
 14[42181805_000000c0] (ss)(nop3) add.u r1.y, r48.x, r0.x
 15[46d00006_20020005] shl.b r1.z, r1.y, 2
 16[42180005_00051010] (nop2) add.u r1.y, c4.x, r1.y
 17[429000f8_100a0006] cmps.u.lt p0.x, r1.z, c2.z
 18[429340ca_100800c4] l18:
 18[429340ca_100800c4] cmps.u.ge hr50.z, r49.x, c2.x
 19[42ad18f9_200000ca] (ss)(nop3) cmps.s.ne p0.y, hr50.z, h(0)
 20[00000200_00000000] (rpt2)nop
 21[00a00000_00000428] br p0.y, #l1085
 22[425000c6_00c41008] sub.u r49.z, c2.x, r49.x
 23[42d000c6_00c62010] min.u r49.z, 16, r49.z
 24[e09a0000_00000000] fence.r.w
 25[300cd00b_00000000] (sy)(ss)mov.u32u32 r2.w, r0.x
 26[e0420000_00000000] bar.g
 27[10001000_00000000] (sy)(ss)nop
 28[465808c7_201300c6] l28:
 28[465808c7_201300c6] (nop3) mull.u r49.w, r49.z, 19
 29[00000200_00000000] (rpt2)nop
 30[429b18f9_00c7000b] (ss)(nop3) cmps.u.ge p0.y, r2.w, r49.w
 31[00000200_00000000] (rpt2)nop
 32[00a00000_0000004c] br p0.y, #l108
 33[42180c0c_2001000b] (nop3) add.u (sat)r3.x, r2.w, 1
 34[4390000d_1022000c] and.b r3.y, r3.x, c8.z
 35[46f8000c_2010000c] (nop2) shr.b r3.x, r3.x, 16
 36[4650000e_1023000d] mull.u r3.z, r3.y, c8.w
 37[46500010_1023000c] mull.u r4.x, r3.x, c8.w
 38[4650000f_1021000d] mull.u r3.w, r3.y, c8.y
 39[46500011_1021000c] mull.u r4.y, r3.x, c8.y
 40[46f8080e_2010000e] (nop3) shr.b r3.z, r3.z, 16
 41[42180810_000e0010] (nop3) add.u r4.x, r4.x, r3.z
 42[43900012_10220010] and.b r4.z, r4.x, c8.z
 43[46f80010_20100010] (nop2) shr.b r4.x, r4.x, 16
 44[4218080f_0012000f] (nop3) add.u r3.w, r3.w, r4.z
 45[46f8080f_2010000f] (nop3) shr.b r3.w, r3.w, 16
 46[4218080f_0010000f] (nop3) add.u r3.w, r3.w, r4.x
 47[42180811_000f0011] (nop3) add.u r4.y, r4.y, r3.w
 48[46f80811_20040011] (nop3) shr.b r4.y, r4.y, 4
 49[46500813_20130011] (nop1) mull.u r4.w, r4.y, 19
 50[61888013_00131020] madsh.m16 r4.w, c8.x, r4.y, r4.w
 51[42180011_001100c4] (nop2) add.u r4.y, r49.x, r4.y
 52[42580813_0013000b] (nop3) sub.u r4.w, r2.w, r4.w
 53[429808f9_20100013] (nop3) cmps.u.lt p0.y, r4.w, 16
 54[00000200_00000000] (rpt2)nop
 55[00b00000_0000000c] br !p0.y, #l67
 56[46500014_20490011] mull.u r5.x, r4.y, 73
 57[46d00013_20020013] shl.b r4.w, r4.w, 2
 58[61888011_00141024] madsh.m16 r4.y, c9.x, r4.y, r5.x
 59[202cc015_00000004] mov.u32u32 r5.y, c1.x
 60[202cc016_00000005] mov.u32u32 r5.z, c1.y
 61[00000000_00000000] nop
 62[42180811_00112001] (nop3) add.u r4.y, 1, r4.y
 63[42180811_00130011] (nop3) add.u r4.y, r4.y, r4.w
 64[00000200_00000000] (rpt2)nop
 65[c0060017_04c54023] ldg.a.u32 r5.w, g[r5.y+(r4.y<<2)], 4
 66[01000000_00000023] jump #l101
 67[4abc08f9_20100013] l67:
 67[4abc08f9_20100013] (jp)(nop3) cmps.s.eq p0.y, r4.w, 16
 68[00000200_00000000] (rpt2)nop
 69[00b00000_0000000a] br !p0.y, #l79
 70[4650001b_20490011] mull.u r6.w, r4.y, 73
 71[202cc01c_00000004] mov.u32u32 r7.x, c1.x
 72[61888011_001b1024] madsh.m16 r4.y, c9.x, r4.y, r6.w
 73[202cc01d_00000005] mov.u32u32 r7.y, c1.y
 74[00000100_00000000] (rpt1)nop
 75[42180811_00112041] (nop3) add.u r4.y, 65, r4.y
 76[00000200_00000000] (rpt2)nop
 77[c0060017_04c70023] ldg.a.u32 r5.w, g[r7.x+(r4.y<<2)], 4
 78[01000000_00000017] jump #l101
 79[4abc08f8_20110013] l79:
 79[4abc08f8_20110013] (jp)(nop3) cmps.s.eq p0.x, r4.w, 17
 80[00000200_00000000] (rpt2)nop
 81[06820000_00000000] predt
 82[4650001e_20490011] mull.u r7.z, r4.y, 73
 83[202cc01f_00000004] mov.u32u32 r7.w, c1.x
 84[61888011_001e1024] madsh.m16 r4.y, c9.x, r4.y, r7.z
 85[202cc020_00000005] mov.u32u32 r8.x, c1.y
 86[00000100_00000000] (rpt1)nop
 87[42180811_00112045] (nop3) add.u r4.y, 69, r4.y
 88[00000200_00000000] (rpt2)nop
 89[c0060017_04c7c023] ldg.a.u32 r5.w, g[r7.w+(r4.y<<2)], 4
 90[07020000_00000000] predf
 91[46500021_20490011] mull.u r8.y, r4.y, 73
 92[202cc022_00000004] mov.u32u32 r8.z, c1.x
 93[202cc023_00000005] mov.u32u32 r8.w, c1.y
 94[61888011_00211024] madsh.m16 r4.y, c9.x, r4.y, r8.y
 95[204cc01a_00000000] mov.u32u32 r6.z, 0
 96[204cc019_00000000] mov.u32u32 r6.y, 0
 97[204cc018_00000000] mov.u32u32 r6.x, 0
 98[00000200_00000000] (rpt2)nop
 99[c0060017_01c88023] ldg.a.u32 r5.w, g[r8.z+(r4.y<<2)], 1
100[07820000_00000000] prede
101[08000600_00000000] l101:
101[08000600_00000000] (jp)(rpt6)nop
102[46d00024_2004000b] shl.b r9.x, r2.w, 4
103[429000f8_100a0006] cmps.u.lt p0.x, r1.z, c2.z
104[4218080b_2040000b] (nop3) add.u r2.w, r2.w, 64
105[00000000_00000000] nop
106[d1064900_0480002e] (sy)stl.u32 l[r9.x], r5.w, 4
107[01000000_ffffffb1] jump #l28
108[280cc0c8_000000c4] l108:
108[280cc0c8_000000c4] (jp)mov.u32u32 r50.x, r49.x
109[e09a0000_00000000] fence.r.w
110[f0421000_00000000] (sy)(ss)bar.g
111[10001000_00000000] (sy)(ss)nop
112[421000c9_00c600c4] l112:
112[421000c9_00c600c4] add.u r50.y, r49.x, r49.z
113[429040d4_00c900c8] cmps.u.lt hr53.x, r50.x, r50.y
114[42ad18f9_200000d4] (ss)(nop3) cmps.s.ne p0.y, hr53.x, h(0)
115[00000200_00000000] (rpt2)nop
116[00906020_000003c7] brao !p0.x, !p0.y, #l1083
117[425000cb_00c400c8] sub.u r50.w, r50.x, r49.x
118[46f000cc_201000cb] shr.b r51.x, r50.w, 16
119[465000cc_00cc2130] mull.u r51.x, 304, r51.x
120[465000cb_213000cb] mull.u r50.w, r50.w, 304
121[46d000cc_201000cc] shl.b r51.x, r51.x, 16
122[421000cc_00cb00cc] add.u r51.x, r51.x, r50.w
123[46500025_10080005] mull.u r9.y, r1.y, c2.x
124[202cc026_00000000] mov.u32u32 r9.z, c0.x
125[61818025_00250005] madsh.m16 r9.y, r1.y, r0.w, r9.y
126[202cc027_00000001] mov.u32u32 r9.w, c0.y
127[61828025_00251008] madsh.m16 r9.y, c2.x, r1.y, r9.y
128[202cc02c_00000002] mov.u32u32 r11.x, c0.z
129[200cd02e_000000cc] (ss)mov.u32u32 r11.z, r51.x
130[202cc02d_00000003] mov.u32u32 r11.y, c0.w
131[42100025_00c80025] add.u r9.y, r9.y, r50.x
132[421000c8_200100c8] add.u r50.x, r50.x, 1
133[204cc02f_03030303] mov.u32u32 r11.w, 0x3030303
134[00000200_00000000] (rpt2)nop
135[c0460034_048b8201] ldl.u32 r13.x, l[r11.z+256], 4
136[c046000b_048b8221] ldl.u32 r2.w, l[r11.z+272], 4
137[c0460018_018b8241] ldl.u32 r6.x, l[r11.z+288], 1
138[c046001d_048b8001] ldl.u32 r7.y, l[r11.z], 4
139[00000100_00000000] (rpt1)nop
140[c0060028_04c9a04b] ldg.a.u32 r10.x, g[r9.z+(r9.y<<4)], 4
141[46d01910_20100034] (ss)(rpt1)shl.b r4.x, (r)r13.x, 16
142[47100034_20100034] ashr.b r13.x, r13.x, 16
143[46d00025_20060025] shl.b r9.y, r9.y, 6
144[47100910_20100010] (rpt1)ashr.b r4.x, (r)r4.x, 16
145[46d00012_20100036] shl.b r4.z, r13.z, 16
146[47100035_20100035] ashr.b r13.y, r13.y, 16
147[42100010_00340010] add.u r4.x, r4.x, r13.x
148[42100030_20040025] add.u r12.x, r9.y, 4
149[c0060019_04cb004b] ldg.a.u32 r6.y, g[r11.x+(r9.y<<2)], 4
150[47100012_20100012] ashr.b r4.z, r4.z, 16
151[46d00013_20100037] shl.b r4.w, r13.w, 16
152[42100010_00110010] add.u r4.x, r4.x, r4.y
153[47100036_20100036] ashr.b r13.z, r13.z, 16
154[42100031_20080025] add.u r12.y, r9.y, 8
155[47100013_20100013] ashr.b r4.w, r4.w, 16
156[c0060021_04cb0061] ldg.a.u32 r8.y, g[r11.x+(r12.x<<2)], 4
157[42100010_00350010] add.u r4.x, r4.x, r13.y
158[46d00014_2010000b] shl.b r5.x, r2.w, 16
159[47100037_20100037] ashr.b r13.w, r13.w, 16
160[46d00015_2010000c] shl.b r5.y, r3.x, 16
161[42100010_00120010] add.u r4.x, r4.x, r4.z
162[47100014_20100014] ashr.b r5.x, r5.x, 16
163[4710000b_2010000b] ashr.b r2.w, r2.w, 16
164[47100015_20100015] ashr.b r5.y, r5.y, 16
165[42100010_00360010] add.u r4.x, r4.x, r13.z
166[46d00016_2010000d] shl.b r5.z, r3.y, 16
167[4710000c_2010000c] ashr.b r3.x, r3.x, 16
168[46d00017_2010000e] shl.b r5.w, r3.z, 16
169[42100010_00130010] add.u r4.x, r4.x, r4.w
170[47100016_20100016] ashr.b r5.z, r5.z, 16
171[4710000d_2010000d] ashr.b r3.y, r3.y, 16
172[42100032_200c0025] add.u r12.z, r9.y, 12
173[42100010_00370010] add.u r4.x, r4.x, r13.w
174[c0060034_04cb0063] ldg.a.u32 r13.x, g[r11.x+(r12.y<<2)], 4
175[47100017_20100017] ashr.b r5.w, r5.w, 16
176[4710000e_2010000e] ashr.b r3.z, r3.z, 16
177[200cc012_0000001d] mov.u32u32 r4.z, r7.y
178[42100010_00140010] add.u r4.x, r4.x, r5.x
179[42100033_20100025] add.u r12.w, r9.y, 16
180[42100038_20140025] add.u r14.x, r9.y, 20
181[42100039_20180025] add.u r14.y, r9.y, 24
182[42100010_000b0010] add.u r4.x, r4.x, r2.w
183[4210003a_201c0025] add.u r14.z, r9.y, 28
184[4210003b_20200025] add.u r14.w, r9.y, 32
185[4210003c_20240025] add.u r15.x, r9.y, 36
186[42100010_00150010] add.u r4.x, r4.x, r5.y
187[4210003d_20280025] add.u r15.y, r9.y, 40
188[4210003e_202c0025] add.u r15.z, r9.y, 44
189[4210003f_20300025] add.u r15.w, r9.y, 48
190[42100010_000c0010] add.u r4.x, r4.x, r3.x
191[42100001_20340025] add.u r0.y, r9.y, 52
192[42100002_20380025] add.u r0.z, r9.y, 56
193[4210000f_203c0025] add.u r3.w, r9.y, 60
194[42180810_00160010] (nop3) add.u r4.x, r4.x, r5.z
195[42180810_000d0010] (nop3) add.u r4.x, r4.x, r3.y
196[42180810_00170010] (nop3) add.u r4.x, r4.x, r5.w
197[42100010_000e0010] add.u r4.x, r4.x, r3.z
198[c006000b_04cb0065] ldg.a.u32 r2.w, g[r11.x+(r12.z<<2)], 4
199[53900011_10250019] (sy)and.b r4.y, r6.y, c9.y
200[43900017_10250021] and.b r5.w, r8.y, c9.y
201[640c8415_002f3002] shrm r5.y, 2, r6.y, r11.w
202[40700028_00180028] mul.f r10.x, r10.x, r6.x
203[66888026_0004601d] dp2acc.mixed.low r9.z, r7.y, r4.y, r1.x
204[668b8027_0004601d] dp2acc.mixed.low r9.w, r7.y, r5.w, r1.x
205[40700929_00180029] (rpt1)mul.f r10.y, (r)r10.y, r6.x
206[66888011_4026601d] dp2acc.mixed.high r4.y, r7.y, r4.y, r9.z
207[4070002b_0018002b] mul.f r10.w, r10.w, r6.x
208[668b8017_40276012] dp2acc.mixed.high r5.w, r4.z, r5.w, r9.w
209[64108418_002f3002] shrm r6.x, 2, r8.y, r11.w
210[668a8011_0011601e] dp2acc.mixed.low r4.y, r7.z, r5.y, r4.y
211[640c8416_002f3004] shrm r5.z, 4, r6.y, r11.w
212[200cc012_0000001d] mov.u32u32 r4.z, r7.y
213[668c0017_0017601e] dp2acc.mixed.low r5.w, r7.z, r6.x, r5.w
214[668a8015_4011601e] dp2acc.mixed.high r5.y, r7.z, r5.y, r4.y
215[43900011_10250034] and.b r4.y, r13.x, c9.y
216[640c8419_002f3006] shrm r6.y, 6, r6.y, r11.w
217[668c0018_4017601e] dp2acc.mixed.high r6.x, r7.z, r6.x, r5.w
218[668b0015_0015601f] dp2acc.mixed.low r5.y, r7.w, r5.z, r5.y
219[66888017_0004601d] dp2acc.mixed.low r5.w, r7.y, r4.y, r1.x
220[64108425_002f3004] shrm r9.y, 4, r8.y, r11.w
221[64108421_002f3006] shrm r8.y, 6, r8.y, r11.w
222[668b0016_4015601f] dp2acc.mixed.high r5.z, r7.w, r5.z, r5.y
223[66888011_40176012] dp2acc.mixed.high r4.y, r4.z, r4.y, r5.w
224[641a0415_002f3002] shrm r5.y, 2, r13.x, r11.w
225[200cc012_0000001d] mov.u32u32 r4.z, r7.y
226[668c8016_00166020] dp2acc.mixed.low r5.z, r8.x, r6.y, r5.z
227[66928018_0018601f] dp2acc.mixed.low r6.x, r7.w, r9.y, r6.x
228[668a8011_0011601e] dp2acc.mixed.low r4.y, r7.z, r5.y, r4.y
229[43900026_10250035] and.b r9.z, r13.y, c9.y
230[668c8019_40166020] dp2acc.mixed.high r6.y, r8.x, r6.y, r5.z
231[641a0416_002f3004] shrm r5.z, 4, r13.x, r11.w
232[668a8015_4011601e] dp2acc.mixed.high r5.y, r7.z, r5.y, r4.y
233[641a0434_002f3006] shrm r13.x, 6, r13.x, r11.w
234[200cc011_00000020] mov.u32u32 r4.y, r8.x
235[66928025_4018601f] dp2acc.mixed.high r9.y, r7.w, r9.y, r6.x
236[668b0015_0015601f] dp2acc.mixed.low r5.y, r7.w, r5.z, r5.y
237[43900018_10250022] and.b r6.x, r8.z, c9.y
238[641a8427_002f3002] shrm r9.w, 2, r13.y, r11.w
239[66908025_00256020] dp2acc.mixed.low r9.y, r8.x, r8.y, r9.y
240[668b0016_4015601f] dp2acc.mixed.high r5.z, r7.w, r5.z, r5.y
241[64058415_002f3002] shrm r5.y, 2, r2.w, r11.w
242[641a8430_002f3004] shrm r12.x, 4, r13.y, r11.w
243[66908021_40256020] dp2acc.mixed.high r8.y, r8.x, r8.y, r9.y
244[669a0016_00166011] dp2acc.mixed.low r5.z, r4.y, r13.x, r5.z
245[200cc011_00000020] mov.u32u32 r4.y, r8.x
246[64110425_002f3004] shrm r9.y, 4, r8.z, r11.w
247[641a8435_002f3006] shrm r13.y, 6, r13.y, r11.w
248[43900031_10250036] and.b r12.y, r13.z, c9.y
249[669a0034_40166011] dp2acc.mixed.high r13.x, r4.y, r13.x, r5.z
250[43900011_1025000b] and.b r4.y, r2.w, c9.y
251[64058416_002f3004] shrm r5.z, 4, r2.w, r11.w
252[6405840b_002f3006] shrm r2.w, 6, r2.w, r11.w
253[641b0432_002f3002] shrm r12.z, 2, r13.z, r11.w
254[66888817_0004e01d] (nop3) dp2acc.mixed.low r5.w, r7.y, r4.y, r1.x
255[6688801d_40176012] dp2acc.mixed.high r7.y, r4.z, r4.y, r5.w
256[c0460011_048b8021] ldl.u32 r4.y, l[r11.z+16], 4
257[43980017_1025001b] (nop2) and.b r5.w, r6.w, c9.y
258[668a881d_001de01e] (nop3) dp2acc.mixed.low r7.y, r7.z, r5.y, r7.y
259[668a801e_401d601e] dp2acc.mixed.high r7.z, r7.z, r5.y, r7.y
260[640d041d_002f3002] shrm r7.y, 2, r6.z, r11.w
261[640e0c15_002f3002] (nop1) shrm r5.y, 2, r7.x, r11.w
262[668b081e_001ee01f] (nop3) dp2acc.mixed.low r7.z, r7.w, r5.z, r7.z
263[668b001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r5.z, r7.z
264[43900016_1025001a] and.b r5.z, r6.z, c9.y
265[640d041e_002f3004] shrm r7.z, 4, r6.z, r11.w
266[640d041a_002f3006] shrm r6.z, 6, r6.z, r11.w
267[668c1021_00216011] (ss)dp2acc.mixed.low r8.y, r4.y, r6.x, r8.y
268[6685801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r2.w, r7.w
269[668b0019_00196011] dp2acc.mixed.low r6.y, r4.y, r5.z, r6.y
270[66930034_00346011] dp2acc.mixed.low r13.x, r4.y, r9.z, r13.x
271[668c0018_40216011] dp2acc.mixed.high r6.x, r4.y, r6.x, r8.y
272[66858020_401f6020] dp2acc.mixed.high r8.x, r8.x, r2.w, r7.w
273[668b0016_40196011] dp2acc.mixed.high r5.z, r4.y, r5.z, r6.y
274[6411041f_002f3002] shrm r7.w, 2, r8.z, r11.w
275[200cc00b_00000014] mov.u32u32 r2.w, r5.x
276[66930026_40346011] dp2acc.mixed.high r9.z, r4.y, r9.z, r13.x
277[668e8016_00166012] dp2acc.mixed.low r5.z, r4.z, r7.y, r5.z
278[668f8018_00186012] dp2acc.mixed.low r6.x, r4.z, r7.w, r6.x
279[64060419_002f3002] shrm r6.y, 2, r3.x, r11.w
280[66938026_00266012] dp2acc.mixed.low r9.z, r4.z, r9.w, r9.z
281[668e801d_40166012] dp2acc.mixed.high r7.y, r4.z, r7.y, r5.z
282[668f801f_40186012] dp2acc.mixed.high r7.w, r4.z, r7.w, r6.x
283[200cc016_00000013] mov.u32u32 r5.z, r4.w
284[66938027_40266012] dp2acc.mixed.high r9.w, r4.z, r9.w, r9.z
285[668f001d_001d6013] dp2acc.mixed.low r7.y, r4.w, r7.z, r7.y
286[64110422_002f3006] shrm r8.z, 6, r8.z, r11.w
287[6692801f_001f6016] dp2acc.mixed.low r7.w, r5.z, r9.y, r7.w
288[200cc016_00000013] mov.u32u32 r5.z, r4.w
289[668f001e_401d6013] dp2acc.mixed.high r7.z, r4.w, r7.z, r7.y
290[6406041d_002f3004] shrm r7.y, 4, r3.x, r11.w
291[66980027_00276013] dp2acc.mixed.low r9.w, r4.w, r12.x, r9.w
292[66928025_401f6016] dp2acc.mixed.high r9.y, r5.z, r9.y, r7.w
293[43900016_1025000c] and.b r5.z, r3.x, c9.y
294[668d001e_001e600b] dp2acc.mixed.low r7.z, r2.w, r6.z, r7.z
295[200cc00b_00000014] mov.u32u32 r2.w, r5.x
296[66980030_40276013] dp2acc.mixed.high r12.x, r4.w, r12.x, r9.w
297[668b0020_00206011] dp2acc.mixed.low r8.x, r4.y, r5.z, r8.x
298[6406040c_002f3006] shrm r3.x, 6, r3.x, r11.w
299[668d001a_401e600b] dp2acc.mixed.high r6.z, r2.w, r6.z, r7.z
300[66910025_00256014] dp2acc.mixed.low r9.y, r5.x, r8.z, r9.y
301[668b0011_40206011] dp2acc.mixed.high r4.y, r4.y, r5.z, r8.x
302[c046001e_048b8041] ldl.u32 r7.z, l[r11.z+32], 4
303[669a8030_00306014] dp2acc.mixed.low r12.x, r5.x, r13.y, r12.x
304[640d8426_002f3004] shrm r9.z, 4, r6.w, r11.w
305[66910022_40256014] dp2acc.mixed.high r8.z, r5.x, r8.z, r9.y
306[668c8011_00116012] dp2acc.mixed.low r4.y, r4.z, r6.y, r4.y
307[669a8035_40306014] dp2acc.mixed.high r13.y, r5.x, r13.y, r12.x
308[640d8425_002f3002] shrm r9.y, 2, r6.w, r11.w
309[64118427_002f3002] shrm r9.w, 2, r8.w, r11.w
310[668c8012_40116012] dp2acc.mixed.high r4.z, r4.z, r6.y, r4.y
311[43900019_10250023] and.b r6.y, r8.w, c9.y
312[641b0434_002f3004] shrm r13.x, 4, r13.z, r11.w
313[668b901a_001a601e] (ss)dp2acc.mixed.low r6.z, r7.z, r5.w, r6.z
314[668e8012_00126013] dp2acc.mixed.low r4.z, r4.w, r7.y, r4.z
315[66988035_0035601e] dp2acc.mixed.low r13.y, r7.z, r12.y, r13.y
316[668c8022_0022601e] dp2acc.mixed.low r8.z, r7.z, r6.y, r8.z
317[668b8017_401a601e] dp2acc.mixed.high r5.w, r7.z, r5.w, r6.z
318[668e8013_40126013] dp2acc.mixed.high r4.w, r4.w, r7.y, r4.z
319[66988031_4035601e] dp2acc.mixed.high r12.y, r7.z, r12.y, r13.y
320[668c8019_4022601e] dp2acc.mixed.high r6.y, r7.z, r6.y, r8.z
321[200cc00b_00000020] mov.u32u32 r2.w, r8.x
322[66860013_00136014] dp2acc.mixed.low r4.w, r5.x, r3.x, r4.w
323[66990031_0031601f] dp2acc.mixed.low r12.y, r7.w, r12.z, r12.y
324[64118430_002f3004] shrm r12.x, 4, r8.w, r11.w
325[640d841b_002f3006] shrm r6.w, 6, r6.w, r11.w
326[66860014_40136014] dp2acc.mixed.high r5.x, r5.x, r3.x, r4.w
327[200cc00c_0000001f] mov.u32u32 r3.x, r7.w
328[64068435_002f3002] shrm r13.y, 2, r3.y, r11.w
329[66990032_4031601f] dp2acc.mixed.high r12.z, r7.w, r12.z, r12.y
330[43900018_1025001c] and.b r6.x, r7.x, c9.y
331[66928017_0017600c] dp2acc.mixed.low r5.w, r3.x, r9.y, r5.w
332[200cc00c_0000001f] mov.u32u32 r3.x, r7.w
333[669a0032_0032600b] dp2acc.mixed.low r12.z, r2.w, r13.x, r12.z
334[200cc00b_00000020] mov.u32u32 r2.w, r8.x
335[641b0436_002f3006] shrm r13.z, 6, r13.z, r11.w
336[66928025_4017600c] dp2acc.mixed.high r9.y, r3.x, r9.y, r5.w
337[43900017_1025000d] and.b r5.w, r3.y, c9.y
338[200cc00c_0000001f] mov.u32u32 r3.x, r7.w
339[64118423_002f3006] shrm r8.w, 6, r8.w, r11.w
340[66930025_00256020] dp2acc.mixed.low r9.y, r8.x, r9.z, r9.y
341[668b8014_0014601e] dp2acc.mixed.low r5.x, r7.z, r5.w, r5.x
342[66938019_0019600c] dp2acc.mixed.low r6.y, r3.x, r9.w, r6.y
343[200cc00c_0000001f] mov.u32u32 r3.x, r7.w
344[66930026_40256020] dp2acc.mixed.high r9.z, r8.x, r9.z, r9.y
345[668b801e_4014601e] dp2acc.mixed.high r7.z, r7.z, r5.w, r5.x
346[c0460011_048b8061] ldl.u32 r4.y, l[r11.z+48], 4
347[669a0034_4032600b] dp2acc.mixed.high r13.x, r2.w, r13.x, r12.z
348[66938027_4019600c] dp2acc.mixed.high r9.w, r3.x, r9.w, r6.y
349[668d8026_00266021] dp2acc.mixed.low r9.z, r8.y, r6.w, r9.z
350[669a801e_001e601f] dp2acc.mixed.low r7.z, r7.w, r13.y, r7.z
351[6406840b_002f3004] shrm r2.w, 4, r3.y, r11.w
352[66980027_00276020] dp2acc.mixed.low r9.w, r8.x, r12.x, r9.w
353[668d801b_40266021] dp2acc.mixed.high r6.w, r8.y, r6.w, r9.z
354[669a801f_401e601f] dp2acc.mixed.high r7.w, r7.w, r13.y, r7.z
355[669b0034_00346021] dp2acc.mixed.low r13.x, r8.y, r13.z, r13.x
356[66980030_40276020] dp2acc.mixed.high r12.x, r8.x, r12.x, r9.w
357[668c101b_001b6011] (ss)dp2acc.mixed.low r6.w, r4.y, r6.x, r6.w
358[6685801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r2.w, r7.w
359[4390001a_10250024] and.b r6.z, r9.x, c9.y
360[66918030_00306021] dp2acc.mixed.low r12.x, r8.y, r8.w, r12.x
361[43900032_10250037] and.b r12.z, r13.w, c9.y
362[6406840d_002f3006] shrm r3.y, 6, r3.y, r11.w
363[669b0036_40346021] dp2acc.mixed.high r13.z, r8.y, r13.z, r13.x
364[668c0018_401b6011] dp2acc.mixed.high r6.x, r4.y, r6.x, r6.w
365[66858020_401f6020] dp2acc.mixed.high r8.x, r8.x, r2.w, r7.w
366[66918023_40306021] dp2acc.mixed.high r8.w, r8.y, r8.w, r12.x
367[66990036_00366011] dp2acc.mixed.low r13.z, r4.y, r12.z, r13.z
368[668a8018_00186012] dp2acc.mixed.low r6.x, r4.z, r5.y, r6.x
369[66868020_00206021] dp2acc.mixed.low r8.x, r8.y, r3.y, r8.x
370[668d0023_00236011] dp2acc.mixed.low r8.w, r4.y, r6.z, r8.w
371[640e0416_002f3004] shrm r5.z, 4, r7.x, r11.w
372[641b841d_002f3002] shrm r7.y, 2, r13.w, r11.w
373[64120417_002f3002] shrm r5.w, 2, r9.x, r11.w
374[66990032_40366011] dp2acc.mixed.high r12.z, r4.y, r12.z, r13.z
375[668a8015_40186012] dp2acc.mixed.high r5.y, r4.z, r5.y, r6.x
376[66868021_40206021] dp2acc.mixed.high r8.y, r8.y, r3.y, r8.x
377[668d001a_40236011] dp2acc.mixed.high r6.z, r4.y, r6.z, r8.w
378[43900018_1025000e] and.b r6.x, r3.z, c9.y
379[668e8032_00326012] dp2acc.mixed.low r12.z, r4.z, r7.y, r12.z
380[668b0015_00156013] dp2acc.mixed.low r5.y, r4.w, r5.z, r5.y
381[668b801a_001a6012] dp2acc.mixed.low r6.z, r4.z, r5.w, r6.z
382[668c0021_00216011] dp2acc.mixed.low r8.y, r4.y, r6.x, r8.y
383[200cc00c_00000013] mov.u32u32 r3.x, r4.w
384[64120419_002f3004] shrm r6.y, 4, r9.x, r11.w
385[641b841e_002f3004] shrm r7.z, 4, r13.w, r11.w
386[200cc00b_00000014] mov.u32u32 r2.w, r5.x
387[6407041f_002f3002] shrm r7.w, 2, r3.z, r11.w
388[640e041c_002f3006] shrm r7.x, 6, r7.x, r11.w
389[668e801d_40326012] dp2acc.mixed.high r7.y, r4.z, r7.y, r12.z
390[c0060030_04cb0067] ldg.a.u32 r12.x, g[r11.x+(r12.w<<2)], 4
391[668b0016_40156013] dp2acc.mixed.high r5.z, r4.w, r5.z, r5.y
392[668b8017_401a6012] dp2acc.mixed.high r5.w, r4.z, r5.w, r6.z
393[668c0011_40216011] dp2acc.mixed.high r4.y, r4.y, r6.x, r8.y
394[668f001d_001d6013] dp2acc.mixed.low r7.y, r4.w, r7.z, r7.y
395[668e0016_0016600b] dp2acc.mixed.low r5.z, r2.w, r7.x, r5.z
396[668c8017_0017600c] dp2acc.mixed.low r5.w, r3.x, r6.y, r5.w
397[668f8011_00116012] dp2acc.mixed.low r4.y, r4.z, r7.w, r4.y
398[200cc00b_00000014] mov.u32u32 r2.w, r5.x
399[200cc00c_00000013] mov.u32u32 r3.x, r4.w
400[64070420_002f3004] shrm r8.x, 4, r3.z, r11.w
401[641b8437_002f3006] shrm r13.w, 6, r13.w, r11.w
402[668f001e_401d6013] dp2acc.mixed.high r7.z, r4.w, r7.z, r7.y
403[668f8012_40116012] dp2acc.mixed.high r4.z, r4.z, r7.w, r4.y
404[668e001c_4016600b] dp2acc.mixed.high r7.x, r2.w, r7.x, r5.z
405[668c8019_4017600c] dp2acc.mixed.high r6.y, r3.x, r6.y, r5.w
406[c0060015_04cb0071] ldg.a.u32 r5.y, g[r11.x+(r14.x<<2)], 4
407[669b801e_001e6014] dp2acc.mixed.low r7.z, r5.x, r13.w, r7.z
408[66900012_00126013] dp2acc.mixed.low r4.z, r4.w, r8.x, r4.z
409[64120424_002f3006] shrm r9.x, 6, r9.x, r11.w
410[6407040e_002f3006] shrm r3.z, 6, r3.z, r11.w
411[669b8037_401e6014] dp2acc.mixed.high r13.w, r5.x, r13.w, r7.z
412[66900013_40126013] dp2acc.mixed.high r4.w, r4.w, r8.x, r4.z
413[c006001d_04cb0073] ldg.a.u32 r7.y, g[r11.x+(r14.y<<2)], 4
414[66920019_0019e014] (nop2) dp2acc.mixed.low r6.y, r5.x, r9.x, r6.y
415[66870013_00136014] dp2acc.mixed.low r4.w, r5.x, r3.z, r4.w
416[66920024_40196014] dp2acc.mixed.high r9.x, r5.x, r9.x, r6.y
417[200cc019_00000010] mov.u32u32 r6.y, r4.x
418[00000000_00000000] nop
419[66870014_40136014] dp2acc.mixed.high r5.x, r5.x, r3.z, r4.w
420[c0060010_04cb0075] ldg.a.u32 r4.x, g[r11.x+(r14.z<<2)], 4
421[c046000b_048b8081] ldl.u32 r2.w, l[r11.z+64], 4
422[53900021_10250030] (sy)and.b r8.y, r12.x, c9.y
423[64180422_002f3002] shrm r8.z, 2, r12.x, r11.w
424[43900025_10250015] and.b r9.y, r5.y, c9.y
425[64180423_002f3004] shrm r8.w, 4, r12.x, r11.w
426[640a8426_002f3002] shrm r9.z, 2, r5.y, r11.w
427[64180430_002f3006] shrm r12.x, 6, r12.x, r11.w
428[640a8427_002f3004] shrm r9.w, 4, r5.y, r11.w
429[43900034_10250010] and.b r13.x, r4.x, c9.y
430[64080438_002f3002] shrm r14.x, 2, r4.x, r11.w
431[43900035_10250031] and.b r13.y, r12.y, c9.y
432[6690901c_001c600b] (ss)dp2acc.mixed.low r7.x, r2.w, r8.y, r7.x
433[66928024_0024600b] dp2acc.mixed.low r9.x, r2.w, r9.y, r9.x
434[200cc01a_0000000b] mov.u32u32 r6.z, r2.w
435[669a0014_0014600b] dp2acc.mixed.low r5.x, r2.w, r13.x, r5.x
436[66908021_401c600b] dp2acc.mixed.high r8.y, r2.w, r8.y, r7.x
437[66928025_4024600b] dp2acc.mixed.high r9.y, r2.w, r9.y, r9.x
438[64080439_002f3004] shrm r14.y, 4, r4.x, r11.w
439[640a8415_002f3006] shrm r5.y, 6, r5.y, r11.w
440[66910021_0021600c] dp2acc.mixed.low r8.y, r3.x, r8.z, r8.y
441[66930025_0025600c] dp2acc.mixed.low r9.y, r3.x, r9.z, r9.y
442[64080410_002f3006] shrm r4.x, 6, r4.x, r11.w
443[640b043a_002f3002] shrm r14.z, 2, r5.z, r11.w
444[66910022_4021600c] dp2acc.mixed.high r8.z, r3.x, r8.z, r8.y
445[43900021_1025001d] and.b r8.y, r7.y, c9.y
446[66930026_4025600c] dp2acc.mixed.high r9.z, r3.x, r9.z, r9.y
447[640e8425_002f3002] shrm r9.y, 2, r7.y, r11.w
448[66918022_0022600d] dp2acc.mixed.low r8.z, r3.y, r8.w, r8.z
449[66908037_0037601a] dp2acc.mixed.low r13.w, r6.z, r8.y, r13.w
450[200cc01a_0000000b] mov.u32u32 r6.z, r2.w
451[66938026_0026600d] dp2acc.mixed.low r9.z, r3.y, r9.w, r9.z
452[66918023_4022600d] dp2acc.mixed.high r8.w, r3.y, r8.w, r8.z
453[669a000b_4014600b] dp2acc.mixed.high r2.w, r2.w, r13.x, r5.x
454[66908021_4037601a] dp2acc.mixed.high r8.y, r6.z, r8.y, r13.w
455[66938027_4026600d] dp2acc.mixed.high r9.w, r3.y, r9.w, r9.z
456[66980023_0023600e] dp2acc.mixed.low r8.w, r3.z, r12.x, r8.w
457[640e8426_002f3004] shrm r9.z, 4, r7.y, r11.w
458[66928021_0021600c] dp2acc.mixed.low r8.y, r3.x, r9.y, r8.y
459[669c000b_000b600c] dp2acc.mixed.low r2.w, r3.x, r14.x, r2.w
460[66980030_4023600e] dp2acc.mixed.high r12.x, r3.z, r12.x, r8.w
461[640e841d_002f3006] shrm r7.y, 6, r7.y, r11.w
462[66928025_4021600c] dp2acc.mixed.high r9.y, r3.x, r9.y, r8.y
463[c0460021_048b80a1] ldl.u32 r8.y, l[r11.z+80], 4
464[669c000c_400b600c] dp2acc.mixed.high r3.x, r3.x, r14.x, r2.w
465[668a8027_0027600e] dp2acc.mixed.low r9.w, r3.z, r5.y, r9.w
466[64188438_002f3002] shrm r14.x, 2, r12.y, r11.w
467[66930025_0025600d] dp2acc.mixed.low r9.y, r3.y, r9.z, r9.y
468[669c800c_000c600d] dp2acc.mixed.low r3.x, r3.y, r14.y, r3.x
469[668a8015_4027600e] dp2acc.mixed.high r5.y, r3.z, r5.y, r9.w
470[64088414_002f3002] shrm r5.x, 2, r4.y, r11.w
471[66930026_4025600d] dp2acc.mixed.high r9.z, r3.y, r9.z, r9.y
472[669c800d_400c600d] dp2acc.mixed.high r3.y, r3.y, r14.y, r3.x
473[4390000c_1025001e] and.b r3.x, r7.z, c9.y
474[669a9030_00306021] (ss)dp2acc.mixed.low r12.x, r8.y, r13.y, r12.x
475[668e8026_0026600e] dp2acc.mixed.low r9.z, r3.z, r7.y, r9.z
476[6688000d_000d600e] dp2acc.mixed.low r3.y, r3.z, r4.x, r3.y
477[64188439_002f3004] shrm r14.y, 4, r12.y, r11.w
478[669a8035_40306021] dp2acc.mixed.high r13.y, r8.y, r13.y, r12.x
479[668e801d_4026600e] dp2acc.mixed.high r7.y, r3.z, r7.y, r9.z
480[43900026_10250016] and.b r9.z, r5.z, c9.y
481[6688000e_400d600e] dp2acc.mixed.high r3.z, r3.z, r4.x, r3.y
482[669c0035_00356022] dp2acc.mixed.low r13.y, r8.z, r14.x, r13.y
483[6686001d_001d6021] dp2acc.mixed.low r7.y, r8.y, r3.x, r7.y
484[66930015_00156021] dp2acc.mixed.low r5.y, r8.y, r9.z, r5.y
485[640b040b_002f3004] shrm r2.w, 4, r5.z, r11.w
486[669c0038_40356022] dp2acc.mixed.high r14.x, r8.z, r14.x, r13.y
487[43900035_10250011] and.b r13.y, r4.y, c9.y
488[66930026_40156021] dp2acc.mixed.high r9.z, r8.y, r9.z, r5.y
489[200cc015_00000022] mov.u32u32 r5.y, r8.z
490[669c8038_00386023] dp2acc.mixed.low r14.x, r8.w, r14.y, r14.x
491[669a800e_000e6021] dp2acc.mixed.low r3.z, r8.y, r13.y, r3.z
492[6686000c_401d6021] dp2acc.mixed.high r3.x, r8.y, r3.x, r7.y
493[c046001a_048b80c1] ldl.u32 r6.z, l[r11.z+96], 4
494[669d0026_00266015] dp2acc.mixed.low r9.z, r5.y, r14.z, r9.z
495[200cc015_00000022] mov.u32u32 r5.y, r8.z
496[64188431_002f3006] shrm r12.y, 6, r12.y, r11.w
497[640f040d_002f3002] shrm r3.y, 2, r7.z, r11.w
498[669c8039_40386023] dp2acc.mixed.high r14.y, r8.w, r14.y, r14.x
499[669a8021_400e6021] dp2acc.mixed.high r8.y, r8.y, r13.y, r3.z
500[669d003a_40266015] dp2acc.mixed.high r14.z, r5.y, r14.z, r9.z
501[6686800c_000c6022] dp2acc.mixed.low r3.x, r8.z, r3.y, r3.x
502[66988039_00396024] dp2acc.mixed.low r14.y, r9.x, r12.y, r14.y
503[668a0021_00216022] dp2acc.mixed.low r8.y, r8.z, r5.x, r8.y
504[6685803a_003a6023] dp2acc.mixed.low r14.z, r8.w, r2.w, r14.z
505[43900036_10250032] and.b r13.z, r12.z, c9.y
506[640f0410_002f3004] shrm r4.x, 4, r7.z, r11.w
507[640b0416_002f3006] shrm r5.z, 6, r5.z, r11.w
508[64088415_002f3004] shrm r5.y, 4, r4.y, r11.w
509[6686800d_400c6022] dp2acc.mixed.high r3.y, r8.z, r3.y, r3.x
510[66988031_40396024] dp2acc.mixed.high r12.y, r9.x, r12.y, r14.y
511[6685800b_403a6023] dp2acc.mixed.high r2.w, r8.w, r2.w, r14.z
512[668a0022_40216022] dp2acc.mixed.high r8.z, r8.z, r5.x, r8.y
513[6688000d_000d6023] dp2acc.mixed.low r3.y, r8.w, r4.x, r3.y
514[669b1031_0031601a] (ss)dp2acc.mixed.low r12.y, r6.z, r13.z, r12.y
515[668b000b_000b6024] dp2acc.mixed.low r2.w, r9.x, r5.z, r2.w
516[668a8022_00226023] dp2acc.mixed.low r8.z, r8.w, r5.y, r8.z
517[43900027_10250017] and.b r9.w, r5.w, c9.y
518[640f041e_002f3006] shrm r7.z, 6, r7.z, r11.w
519[64088411_002f3006] shrm r4.y, 6, r4.y, r11.w
520[64190421_002f3002] shrm r8.y, 2, r12.z, r11.w
521[66880010_400d6023] dp2acc.mixed.high r4.x, r8.w, r4.x, r3.y
522[669b0036_4031601a] dp2acc.mixed.high r13.z, r6.z, r13.z, r12.y
523[668b0016_400b6024] dp2acc.mixed.high r5.z, r9.x, r5.z, r2.w
524[668a8023_40226023] dp2acc.mixed.high r8.w, r8.w, r5.y, r8.z
525[200cc00b_00000024] mov.u32u32 r2.w, r9.x
526[66908036_0036601b] dp2acc.mixed.low r13.z, r6.w, r8.y, r13.z
527[66938016_0016601a] dp2acc.mixed.low r5.z, r6.z, r9.w, r5.z
528[66888023_00236024] dp2acc.mixed.low r8.w, r9.x, r4.y, r8.w
529[668f0010_0010600b] dp2acc.mixed.low r4.x, r2.w, r7.z, r4.x
530[200cc00b_00000024] mov.u32u32 r2.w, r9.x
531[200cc00c_0000001b] mov.u32u32 r3.x, r6.w
532[4390000d_1025001f] and.b r3.y, r7.w, c9.y
533[66908021_4036601b] dp2acc.mixed.high r8.y, r6.w, r8.y, r13.z
534[66938027_4016601a] dp2acc.mixed.high r9.w, r6.z, r9.w, r5.z
535[668f001e_4010600b] dp2acc.mixed.high r7.z, r2.w, r7.z, r4.x
536[66888024_40236024] dp2acc.mixed.high r9.x, r9.x, r4.y, r8.w
537[43900036_10250012] and.b r13.z, r4.z, c9.y
538[200cc00b_0000001a] mov.u32u32 r2.w, r6.z
539[640b8423_002f3002] shrm r8.w, 2, r5.w, r11.w
540[6686801e_001e601a] dp2acc.mixed.low r7.z, r6.z, r3.y, r7.z
541[640b8425_002f3004] shrm r9.y, 4, r5.w, r11.w
542[669b0024_0024600b] dp2acc.mixed.low r9.x, r2.w, r13.z, r9.x
543[66918027_0027600c] dp2acc.mixed.low r9.w, r3.x, r8.w, r9.w
544[200cc00b_0000001a] mov.u32u32 r2.w, r6.z
545[200cc00c_0000001b] mov.u32u32 r3.x, r6.w
546[64090430_002f3002] shrm r12.x, 2, r4.z, r11.w
547[640f8426_002f3002] shrm r9.z, 2, r7.w, r11.w
548[6686800d_401e601a] dp2acc.mixed.high r3.y, r6.z, r3.y, r7.z
549[66918023_4027600c] dp2acc.mixed.high r8.w, r3.x, r8.w, r9.w
550[669b001a_4024600b] dp2acc.mixed.high r6.z, r2.w, r13.z, r9.x
551[c0460034_048b80e1] ldl.u32 r13.x, l[r11.z+112], 4
552[64090431_002f3004] shrm r12.y, 4, r4.z, r11.w
553[6693000d_000d601b] dp2acc.mixed.low r3.y, r6.w, r9.z, r3.y
554[66928023_0023601c] dp2acc.mixed.low r8.w, r7.x, r9.y, r8.w
555[6698001a_001a601b] dp2acc.mixed.low r6.z, r6.w, r12.x, r6.z
556[64190422_002f3004] shrm r8.z, 4, r12.z, r11.w
557[640b8417_002f3006] shrm r5.w, 6, r5.w, r11.w
558[200cc00c_0000001d] mov.u32u32 r3.x, r7.y
559[640f8427_002f3004] shrm r9.w, 4, r7.w, r11.w
560[66930026_400d601b] dp2acc.mixed.high r9.z, r6.w, r9.z, r3.y
561[66928025_4023601c] dp2acc.mixed.high r9.y, r7.x, r9.y, r8.w
562[6698001b_401a601b] dp2acc.mixed.high r6.w, r6.w, r12.x, r6.z
563[66910021_0021601c] dp2acc.mixed.low r8.y, r7.x, r8.z, r8.y
564[66938026_0026601c] dp2acc.mixed.low r9.z, r7.x, r9.w, r9.z
565[668b8025_0025600c] dp2acc.mixed.low r9.y, r3.x, r5.w, r9.y
566[6698801b_001b601c] dp2acc.mixed.low r6.w, r7.x, r12.y, r6.w
567[200cc00c_0000001d] mov.u32u32 r3.x, r7.y
568[64090412_002f3006] shrm r4.z, 6, r4.z, r11.w
569[64190432_002f3006] shrm r12.z, 6, r12.z, r11.w
570[640f841f_002f3006] shrm r7.w, 6, r7.w, r11.w
571[66910022_4021601c] dp2acc.mixed.high r8.z, r7.x, r8.z, r8.y
572[66938027_4026601c] dp2acc.mixed.high r9.w, r7.x, r9.w, r9.z
573[668b8017_4025600c] dp2acc.mixed.high r5.w, r3.x, r5.w, r9.y
574[6698801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r12.y, r6.w
575[200cc00c_0000001d] mov.u32u32 r3.x, r7.y
576[66990022_0022601d] dp2acc.mixed.low r8.z, r7.y, r12.z, r8.z
577[43900038_10250033] and.b r14.x, r12.w, c9.y
578[6689001c_001c601d] dp2acc.mixed.low r7.x, r7.y, r4.z, r7.x
579[668f8027_0027600c] dp2acc.mixed.low r9.w, r3.x, r7.w, r9.w
580[200cc00c_0000001d] mov.u32u32 r3.x, r7.y
581[4390000e_10250020] and.b r3.z, r8.x, c9.y
582[4390000b_10250018] and.b r2.w, r6.x, c9.y
583[200cd011_00000034] (ss)mov.u32u32 r4.y, r13.x
584[66990032_4022601d] dp2acc.mixed.high r12.z, r7.y, r12.z, r8.z
585[c0460021_048b8101] ldl.u32 r8.y, l[r11.z+128], 4
586[668f801f_4027600c] dp2acc.mixed.high r7.w, r3.x, r7.w, r9.w
587[6689001d_401c601d] dp2acc.mixed.high r7.y, r7.y, r4.z, r7.x
588[43900012_10250013] and.b r4.z, r4.w, c9.y
589[66858017_00176034] dp2acc.mixed.low r5.w, r13.x, r2.w, r5.w
590[669c0032_00326011] dp2acc.mixed.low r12.z, r4.y, r14.x, r12.z
591[6687001f_001f6034] dp2acc.mixed.low r7.w, r13.x, r3.z, r7.w
592[6689001d_001d6034] dp2acc.mixed.low r7.y, r13.x, r4.z, r7.y
593[200cc011_00000034] mov.u32u32 r4.y, r13.x
594[64198439_002f3002] shrm r14.y, 2, r12.w, r11.w
595[64098414_002f3002] shrm r5.x, 2, r4.w, r11.w
596[64100410_002f3002] shrm r4.x, 2, r8.x, r11.w
597[640c040c_002f3002] shrm r3.x, 2, r6.x, r11.w
598[6685800b_40176034] dp2acc.mixed.high r2.w, r13.x, r2.w, r5.w
599[6687000e_401f6034] dp2acc.mixed.high r3.z, r13.x, r3.z, r7.w
600[669c0038_40326011] dp2acc.mixed.high r14.x, r4.y, r14.x, r12.z
601[66890034_401d6034] dp2acc.mixed.high r13.x, r13.x, r4.z, r7.y
602[c006001a_04cb0077] ldg.a.u32 r6.z, g[r11.x+(r14.w<<2)], 4
603[6686000b_000b6035] dp2acc.mixed.low r2.w, r13.y, r3.x, r2.w
604[6688000e_000e6035] dp2acc.mixed.low r3.z, r13.y, r4.x, r3.z
605[669c8038_00386035] dp2acc.mixed.low r14.x, r13.y, r14.y, r14.x
606[668a0034_00346035] dp2acc.mixed.low r13.x, r13.y, r5.x, r13.x
607[6419843a_002f3004] shrm r14.z, 4, r12.w, r11.w
608[64098415_002f3004] shrm r5.y, 4, r4.w, r11.w
609[640c040d_002f3004] shrm r3.y, 4, r6.x, r11.w
610[64100411_002f3004] shrm r4.y, 4, r8.x, r11.w
611[6686000c_400b6035] dp2acc.mixed.high r3.x, r13.y, r3.x, r2.w
612[66880010_400e6035] dp2acc.mixed.high r4.x, r13.y, r4.x, r3.z
613[669c8039_40386035] dp2acc.mixed.high r14.y, r13.y, r14.y, r14.x
614[668a0035_40346035] dp2acc.mixed.high r13.y, r13.y, r5.x, r13.x
615[6686800c_000c6036] dp2acc.mixed.low r3.x, r13.z, r3.y, r3.x
616[66888010_00106036] dp2acc.mixed.low r4.x, r13.z, r4.y, r4.x
617[669d0039_00396036] dp2acc.mixed.low r14.y, r13.z, r14.z, r14.y
618[668a8035_00356036] dp2acc.mixed.low r13.y, r13.z, r5.y, r13.y
619[64198433_002f3006] shrm r12.w, 6, r12.w, r11.w
620[64098413_002f3006] shrm r4.w, 6, r4.w, r11.w
621[640c0418_002f3006] shrm r6.x, 6, r6.x, r11.w
622[64100420_002f3006] shrm r8.x, 6, r8.x, r11.w
623[6686800d_400c6036] dp2acc.mixed.high r3.y, r13.z, r3.y, r3.x
624[66888011_40106036] dp2acc.mixed.high r4.y, r13.z, r4.y, r4.x
625[669d003a_40396036] dp2acc.mixed.high r14.z, r13.z, r14.z, r14.y
626[668a8036_40356036] dp2acc.mixed.high r13.z, r13.z, r5.y, r13.y
627[668c000d_000d6037] dp2acc.mixed.low r3.y, r13.w, r6.x, r3.y
628[66900011_00116037] dp2acc.mixed.low r4.y, r13.w, r8.x, r4.y
629[6699803a_003a6037] dp2acc.mixed.low r14.z, r13.w, r12.w, r14.z
630[66898036_00366037] dp2acc.mixed.low r13.z, r13.w, r4.w, r13.z
631[668c0018_400d6037] dp2acc.mixed.high r6.x, r13.w, r6.x, r3.y
632[66900020_40116037] dp2acc.mixed.high r8.x, r13.w, r8.x, r4.y
633[66998033_403a6037] dp2acc.mixed.high r12.w, r13.w, r12.w, r14.z
634[00001000_00000000] (ss)nop
635[c0060038_04cb0079] ldg.a.u32 r14.x, g[r11.x+(r15.x<<2)], 4
636[c006000b_04cb007b] ldg.a.u32 r2.w, g[r11.x+(r15.y<<2)], 4
637[66898037_40366037] dp2acc.mixed.high r13.w, r13.w, r4.w, r13.z
638[c0060010_04cb007d] ldg.a.u32 r4.x, g[r11.x+(r15.z<<2)], 4
639[200cc015_00000022] mov.u32u32 r5.y, r8.z
640[53900014_1025001a] (sy)and.b r5.x, r6.z, c9.y
641[640d041e_002f3002] shrm r7.z, 2, r6.z, r11.w
642[43900025_10250038] and.b r9.y, r14.x, c9.y
643[43900030_1025000b] and.b r12.x, r2.w, c9.y
644[668a0033_00336021] dp2acc.mixed.low r12.w, r8.y, r5.x, r12.w
645[640d041f_002f3004] shrm r7.w, 4, r6.z, r11.w
646[66928018_00186021] dp2acc.mixed.low r6.x, r8.y, r9.y, r6.x
647[66980020_00206021] dp2acc.mixed.low r8.x, r8.y, r12.x, r8.x
648[668a0014_40336021] dp2acc.mixed.high r5.x, r8.y, r5.x, r12.w
649[641c0426_002f3002] shrm r9.z, 2, r14.x, r11.w
650[64058434_002f3002] shrm r13.x, 2, r2.w, r11.w
651[66928025_40186021] dp2acc.mixed.high r9.y, r8.y, r9.y, r6.x
652[668f0014_00146015] dp2acc.mixed.low r5.x, r5.y, r7.z, r5.x
653[200cc015_00000022] mov.u32u32 r5.y, r8.z
654[66980030_40206021] dp2acc.mixed.high r12.x, r8.y, r12.x, r8.x
655[64080418_002f3002] shrm r6.x, 2, r4.x, r11.w
656[66930025_00256022] dp2acc.mixed.low r9.y, r8.z, r9.z, r9.y
657[668f001e_40146015] dp2acc.mixed.high r7.z, r5.y, r7.z, r5.x
658[43900014_10250010] and.b r5.x, r4.x, c9.y
659[200cc015_00000022] mov.u32u32 r5.y, r8.z
660[641c0427_002f3004] shrm r9.w, 4, r14.x, r11.w
661[668f801e_001e6023] dp2acc.mixed.low r7.z, r8.w, r7.w, r7.z
662[668a0037_00376021] dp2acc.mixed.low r13.w, r8.y, r5.x, r13.w
663[669a0030_00306015] dp2acc.mixed.low r12.x, r5.y, r13.x, r12.x
664[200cc015_00000022] mov.u32u32 r5.y, r8.z
665[64058435_002f3004] shrm r13.y, 4, r2.w, r11.w
666[668a0021_40376021] dp2acc.mixed.high r8.y, r8.y, r5.x, r13.w
667[640d041a_002f3006] shrm r6.z, 6, r6.z, r11.w
668[66930026_40256022] dp2acc.mixed.high r9.z, r8.z, r9.z, r9.y
669[668f801f_401e6023] dp2acc.mixed.high r7.w, r8.w, r7.w, r7.z
670[668c0021_00216022] dp2acc.mixed.low r8.y, r8.z, r6.x, r8.y
671[669a0034_40306015] dp2acc.mixed.high r13.x, r5.y, r13.x, r12.x
672[6408041e_002f3004] shrm r7.z, 4, r4.x, r11.w
673[66938026_00266023] dp2acc.mixed.low r9.z, r8.w, r9.w, r9.z
674[668c0022_40216022] dp2acc.mixed.high r8.z, r8.z, r6.x, r8.y
675[668d001f_001f6024] dp2acc.mixed.low r7.w, r9.x, r6.z, r7.w
676[669a8034_00346023] dp2acc.mixed.low r13.x, r8.w, r13.y, r13.x
677[66938027_40266023] dp2acc.mixed.high r9.w, r8.w, r9.w, r9.z
678[668f0022_00226023] dp2acc.mixed.low r8.z, r8.w, r7.z, r8.z
679[668d001a_401f6024] dp2acc.mixed.high r6.z, r9.x, r6.z, r7.w
680[669a8035_40346023] dp2acc.mixed.high r13.y, r8.w, r13.y, r13.x
681[641c0438_002f3006] shrm r14.x, 6, r14.x, r11.w
682[668f0023_40226023] dp2acc.mixed.high r8.w, r8.w, r7.z, r8.z
683[c046001f_048b8121] ldl.u32 r7.w, l[r11.z+144], 4
684[6405840b_002f3006] shrm r2.w, 6, r2.w, r11.w
685[43900015_1025001b] and.b r5.y, r6.w, c9.y
686[64080410_002f3006] shrm r4.x, 6, r4.x, r11.w
687[669c0027_00276024] dp2acc.mixed.low r9.w, r9.x, r14.x, r9.w
688[66858035_00356024] dp2acc.mixed.low r13.y, r9.x, r2.w, r13.y
689[43900031_1025000c] and.b r12.y, r3.x, c9.y
690[66880023_00236024] dp2acc.mixed.low r8.w, r9.x, r4.x, r8.w
691[669c0038_40276024] dp2acc.mixed.high r14.x, r9.x, r14.x, r9.w
692[6685800b_40356024] dp2acc.mixed.high r2.w, r9.x, r2.w, r13.y
693[64060432_002f3002] shrm r12.z, 2, r3.x, r11.w
694[668a901a_001a601f] (ss)dp2acc.mixed.low r6.z, r7.w, r5.y, r6.z
695[66880024_40236024] dp2acc.mixed.high r9.x, r9.x, r4.x, r8.w
696[200cc010_0000001f] mov.u32u32 r4.x, r7.w
697[640d8423_002f3002] shrm r8.w, 2, r6.w, r11.w
698[668a8015_401a601f] dp2acc.mixed.high r5.y, r7.w, r5.y, r6.z
699[43900026_10250039] and.b r9.z, r14.y, c9.y
700[6698800b_000b6010] dp2acc.mixed.low r2.w, r4.x, r12.y, r2.w
701[200cc010_0000001f] mov.u32u32 r4.x, r7.w
702[66918015_00156020] dp2acc.mixed.low r5.y, r8.x, r8.w, r5.y
703[66930038_0038601f] dp2acc.mixed.low r14.x, r7.w, r9.z, r14.x
704[64060433_002f3004] shrm r12.w, 4, r3.x, r11.w
705[66988031_400b6010] dp2acc.mixed.high r12.y, r4.x, r12.y, r2.w
706[66918023_40156020] dp2acc.mixed.high r8.w, r8.x, r8.w, r5.y
707[43900015_10250011] and.b r5.y, r4.y, c9.y
708[64088434_002f3002] shrm r13.x, 2, r4.y, r11.w
709[66990031_00316020] dp2acc.mixed.low r12.y, r8.x, r12.z, r12.y
710[641c8427_002f3002] shrm r9.w, 2, r14.y, r11.w
711[668a8024_0024601f] dp2acc.mixed.low r9.x, r7.w, r5.y, r9.x
712[66930026_4038601f] dp2acc.mixed.high r9.z, r7.w, r9.z, r14.x
713[66990032_40316020] dp2acc.mixed.high r12.z, r8.x, r12.z, r12.y
714[640d8425_002f3004] shrm r9.y, 4, r6.w, r11.w
715[668a801f_4024601f] dp2acc.mixed.high r7.w, r7.w, r5.y, r9.x
716[c0460014_048b8141] ldl.u32 r5.x, l[r11.z+160], 4
717[66938026_00266020] dp2acc.mixed.low r9.z, r8.x, r9.w, r9.z
718[66998032_00326021] dp2acc.mixed.low r12.z, r8.y, r12.w, r12.z
719[641c8430_002f3004] shrm r12.x, 4, r14.y, r11.w
720[669a001f_001f6020] dp2acc.mixed.low r7.w, r8.x, r13.x, r7.w
721[64088435_002f3004] shrm r13.y, 4, r4.y, r11.w
722[6406040c_002f3006] shrm r3.x, 6, r3.x, r11.w
723[200cc010_00000021] mov.u32u32 r4.x, r8.y
724[66938027_40266020] dp2acc.mixed.high r9.w, r8.x, r9.w, r9.z
725[66998033_40326021] dp2acc.mixed.high r12.w, r8.y, r12.w, r12.z
726[669a0020_401f6020] dp2acc.mixed.high r8.x, r8.x, r13.x, r7.w
727[66928023_00236010] dp2acc.mixed.low r8.w, r4.x, r9.y, r8.w
728[66980027_00276021] dp2acc.mixed.low r9.w, r8.y, r12.x, r9.w
729[66860033_00336022] dp2acc.mixed.low r12.w, r8.z, r3.x, r12.w
730[669a8020_00206021] dp2acc.mixed.low r8.x, r8.y, r13.y, r8.x
731[200cc010_00000021] mov.u32u32 r4.x, r8.y
732[640d841b_002f3006] shrm r6.w, 6, r6.w, r11.w
733[200cd00b_00000014] (ss)mov.u32u32 r2.w, r5.x
734[641c8439_002f3006] shrm r14.y, 6, r14.y, r11.w
735[64088411_002f3006] shrm r4.y, 6, r4.y, r11.w
736[43900032_1025000d] and.b r12.z, r3.y, c9.y
737[66980030_40276021] dp2acc.mixed.high r12.x, r8.y, r12.x, r9.w
738[6686000c_40336022] dp2acc.mixed.high r3.x, r8.z, r3.x, r12.w
739[66928025_40236010] dp2acc.mixed.high r9.y, r4.x, r9.y, r8.w
740[669a8021_40206021] dp2acc.mixed.high r8.y, r8.y, r13.y, r8.x
741[669c8030_00306022] dp2acc.mixed.low r12.x, r8.z, r14.y, r12.x
742[6699000c_000c600b] dp2acc.mixed.low r3.x, r2.w, r12.z, r3.x
743[668d8025_00256022] dp2acc.mixed.low r9.y, r8.z, r6.w, r9.y
744[66888021_00216022] dp2acc.mixed.low r8.y, r8.z, r4.y, r8.y
745[200cc00b_00000014] mov.u32u32 r2.w, r5.x
746[43900034_10250012] and.b r13.x, r4.z, c9.y
747[43900027_1025003a] and.b r9.w, r14.z, c9.y
748[43900020_1025001c] and.b r8.x, r7.x, c9.y
749[669c8039_40306022] dp2acc.mixed.high r14.y, r8.z, r14.y, r12.x
750[668d801b_40256022] dp2acc.mixed.high r6.w, r8.z, r6.w, r9.y
751[66990032_400c600b] dp2acc.mixed.high r12.z, r2.w, r12.z, r3.x
752[66888022_40216022] dp2acc.mixed.high r8.z, r8.z, r4.y, r8.y
753[200cc00b_00000014] mov.u32u32 r2.w, r5.x
754[66938039_00396014] dp2acc.mixed.low r14.y, r5.x, r9.w, r14.y
755[6690001b_001b6014] dp2acc.mixed.low r6.w, r5.x, r8.x, r6.w
756[64090436_002f3002] shrm r13.z, 2, r4.z, r11.w
757[669a0022_0022600b] dp2acc.mixed.low r8.z, r2.w, r13.x, r8.z
758[200cc00b_00000014] mov.u32u32 r2.w, r5.x
759[640e0423_002f3002] shrm r8.w, 2, r7.x, r11.w
760[64068430_002f3002] shrm r12.x, 2, r3.y, r11.w
761[641d0425_002f3002] shrm r9.y, 2, r14.z, r11.w
762[200cc00c_00000015] mov.u32u32 r3.x, r5.y
763[66938027_40396014] dp2acc.mixed.high r9.w, r5.x, r9.w, r14.y
764[66900020_401b6014] dp2acc.mixed.high r8.x, r5.x, r8.x, r6.w
765[669a0014_4022600b] dp2acc.mixed.high r5.x, r2.w, r13.x, r8.z
766[66980032_00326015] dp2acc.mixed.low r12.z, r5.y, r12.x, r12.z
767[66928027_0027600c] dp2acc.mixed.low r9.w, r3.x, r9.y, r9.w
768[66918020_00206015] dp2acc.mixed.low r8.x, r5.y, r8.w, r8.x
769[669b0014_00146015] dp2acc.mixed.low r5.x, r5.y, r13.z, r5.x
770[200cc00c_00000015] mov.u32u32 r3.x, r5.y
771[64090437_002f3004] shrm r13.w, 4, r4.z, r11.w
772[64068431_002f3004] shrm r12.y, 4, r3.y, r11.w
773[640e0424_002f3004] shrm r9.x, 4, r7.x, r11.w
774[641d0426_002f3004] shrm r9.z, 4, r14.z, r11.w
775[66980030_40326015] dp2acc.mixed.high r12.x, r5.y, r12.x, r12.z
776[66918023_40206015] dp2acc.mixed.high r8.w, r5.y, r8.w, r8.x
777[c046001e_048b8161] ldl.u32 r7.z, l[r11.z+176], 4
778[66928025_4027600c] dp2acc.mixed.high r9.y, r3.x, r9.y, r9.w
779[669b0015_40146015] dp2acc.mixed.high r5.y, r5.y, r13.z, r5.x
780[66988030_00306016] dp2acc.mixed.low r12.x, r5.z, r12.y, r12.x
781[66920023_00236016] dp2acc.mixed.low r8.w, r5.z, r9.x, r8.w
782[66930025_00256016] dp2acc.mixed.low r9.y, r5.z, r9.z, r9.y
783[669b8015_00156016] dp2acc.mixed.low r5.y, r5.z, r13.w, r5.y
784[64090412_002f3006] shrm r4.z, 6, r4.z, r11.w
785[6406840d_002f3006] shrm r3.y, 6, r3.y, r11.w
786[640e041c_002f3006] shrm r7.x, 6, r7.x, r11.w
787[641d043a_002f3006] shrm r14.z, 6, r14.z, r11.w
788[200cc00c_00000017] mov.u32u32 r3.x, r5.w
789[66988031_40306016] dp2acc.mixed.high r12.y, r5.z, r12.y, r12.x
790[66920024_40236016] dp2acc.mixed.high r9.x, r5.z, r9.x, r8.w
791[66930026_40256016] dp2acc.mixed.high r9.z, r5.z, r9.z, r9.y
792[669b8016_40156016] dp2acc.mixed.high r5.z, r5.z, r13.w, r5.y
793[66868031_0031600c] dp2acc.mixed.low r12.y, r3.x, r3.y, r12.y
794[668e0024_00246017] dp2acc.mixed.low r9.x, r5.w, r7.x, r9.x
795[669d0026_00266017] dp2acc.mixed.low r9.z, r5.w, r14.z, r9.z
796[66890016_00166017] dp2acc.mixed.low r5.z, r5.w, r4.z, r5.z
797[200cc00c_00000017] mov.u32u32 r3.x, r5.w
798[43900033_1025000e] and.b r12.w, r3.z, c9.y
799[43900035_10250013] and.b r13.y, r4.w, c9.y
800[43900022_1025001d] and.b r8.z, r7.y, c9.y
801[200cd00b_0000001e] (ss)mov.u32u32 r2.w, r7.z
802[43900025_1025003b] and.b r9.y, r14.w, c9.y
803[668e001c_40246017] dp2acc.mixed.high r7.x, r5.w, r7.x, r9.x
804[669d003a_40266017] dp2acc.mixed.high r14.z, r5.w, r14.z, r9.z
805[6686800d_4031600c] dp2acc.mixed.high r3.y, r3.x, r3.y, r12.y
806[66890017_40166017] dp2acc.mixed.high r5.w, r5.w, r4.z, r5.z
807[6691001c_001c600b] dp2acc.mixed.low r7.x, r2.w, r8.z, r7.x
808[6692803a_003a601e] dp2acc.mixed.low r14.z, r7.z, r9.y, r14.z
809[6699800d_000d601e] dp2acc.mixed.low r3.y, r7.z, r12.w, r3.y
810[669a8017_0017601e] dp2acc.mixed.low r5.w, r7.z, r13.y, r5.w
811[200cc00b_0000001e] mov.u32u32 r2.w, r7.z
812[64098432_002f3002] shrm r12.z, 2, r4.w, r11.w
813[64070430_002f3002] shrm r12.x, 2, r3.z, r11.w
814[640e8423_002f3002] shrm r8.w, 2, r7.y, r11.w
815[641d8426_002f3002] shrm r9.z, 2, r14.w, r11.w
816[66928025_403a601e] dp2acc.mixed.high r9.y, r7.z, r9.y, r14.z
817[66998033_400d601e] dp2acc.mixed.high r12.w, r7.z, r12.w, r3.y
818[66910022_401c600b] dp2acc.mixed.high r8.z, r2.w, r8.z, r7.x
819[669a801e_4017601e] dp2acc.mixed.high r7.z, r7.z, r13.y, r5.w
820[c0060034_04cb007f] ldg.a.u32 r13.x, g[r11.x+(r15.w<<2)], 4
821[00001000_00000000] (ss)nop
822[c046003c_048b8181] ldl.u32 r15.x, l[r11.z+192], 4
823[66930025_0025601f] dp2acc.mixed.low r9.y, r7.w, r9.z, r9.y
824[66980033_0033601f] dp2acc.mixed.low r12.w, r7.w, r12.x, r12.w
825[66918022_0022601f] dp2acc.mixed.low r8.z, r7.w, r8.w, r8.z
826[6699001e_001e601f] dp2acc.mixed.low r7.z, r7.w, r12.z, r7.z
827[641d8427_002f3004] shrm r9.w, 4, r14.w, r11.w
828[640e8424_002f3004] shrm r9.x, 4, r7.y, r11.w
829[64070431_002f3004] shrm r12.y, 4, r3.z, r11.w
830[66930026_4025601f] dp2acc.mixed.high r9.z, r7.w, r9.z, r9.y
831[66980030_4033601f] dp2acc.mixed.high r12.x, r7.w, r12.x, r12.w
832[66918023_4022601f] dp2acc.mixed.high r8.w, r7.w, r8.w, r8.z
833[64098433_002f3004] shrm r12.w, 4, r4.w, r11.w
834[6699001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r12.z, r7.z
835[66938026_00266020] dp2acc.mixed.low r9.z, r8.x, r9.w, r9.z
836[66988030_00306020] dp2acc.mixed.low r12.x, r8.x, r12.y, r12.x
837[66920023_00236020] dp2acc.mixed.low r8.w, r8.x, r9.x, r8.w
838[6699801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r12.w, r7.w
839[640e841d_002f3006] shrm r7.y, 6, r7.y, r11.w
840[6407040e_002f3006] shrm r3.z, 6, r3.z, r11.w
841[64098413_002f3006] shrm r4.w, 6, r4.w, r11.w
842[66938027_40266020] dp2acc.mixed.high r9.w, r8.x, r9.w, r9.z
843[66988031_40306020] dp2acc.mixed.high r12.y, r8.x, r12.y, r12.x
844[66920024_40236020] dp2acc.mixed.high r9.x, r8.x, r9.x, r8.w
845[66998020_401f6020] dp2acc.mixed.high r8.x, r8.x, r12.w, r7.w
846[200cc00c_00000021] mov.u32u32 r3.x, r8.y
847[641d843b_002f3006] shrm r14.w, 6, r14.w, r11.w
848[66870031_00316021] dp2acc.mixed.low r12.y, r8.y, r3.z, r12.y
849[668e8024_00246021] dp2acc.mixed.low r9.x, r8.y, r7.y, r9.x
850[66898020_00206021] dp2acc.mixed.low r8.x, r8.y, r4.w, r8.x
851[669d8027_0027600c] dp2acc.mixed.low r9.w, r3.x, r14.w, r9.w
852[6687000e_40316021] dp2acc.mixed.high r3.z, r8.y, r3.z, r12.y
853[668e801d_40246021] dp2acc.mixed.high r7.y, r8.y, r7.y, r9.x
854[200cc00c_00000021] mov.u32u32 r3.x, r8.y
855[66898021_40206021] dp2acc.mixed.high r8.y, r8.y, r4.w, r8.x
856[c0060010_04cb0003] ldg.a.u32 r4.x, g[r11.x+(r0.y<<2)], 4
857[c0060014_04cb0005] ldg.a.u32 r5.x, g[r11.x+(r0.z<<2)], 4
858[c0060022_04cb001f] ldg.a.u32 r8.z, g[r11.x+(r3.w<<2)], 4
859[00000100_00000000] (rpt1)nop
860[669d803b_4027600c] dp2acc.mixed.high r14.w, r3.x, r14.w, r9.w
861[5390003a_10250010] (sy)and.b r14.z, r4.x, c9.y
862[43900030_10250034] and.b r12.x, r13.x, c9.y
863[64080401_002f3002] shrm r0.y, 2, r4.x, r11.w
864[641a0438_002f3002] shrm r14.x, 2, r13.x, r11.w
865[669d103b_003b603c] (ss)dp2acc.mixed.low r14.w, r15.x, r14.z, r14.w
866[6698001d_001d603c] dp2acc.mixed.low r7.y, r15.x, r12.x, r7.y
867[64080402_002f3004] shrm r0.z, 4, r4.x, r11.w
868[641a0439_002f3004] shrm r14.y, 4, r13.x, r11.w
869[669d003a_403b603c] dp2acc.mixed.high r14.z, r15.x, r14.z, r14.w
870[66980030_401d603c] dp2acc.mixed.high r12.x, r15.x, r12.x, r7.y
871[4390001a_10250014] and.b r6.z, r5.x, c9.y
872[640a041e_002f3002] shrm r7.z, 2, r5.x, r11.w
873[6680803a_003a603d] dp2acc.mixed.low r14.z, r15.y, r0.y, r14.z
874[669c0030_0030603d] dp2acc.mixed.low r12.x, r15.y, r14.x, r12.x
875[641a0434_002f3006] shrm r13.x, 6, r13.x, r11.w
876[640a041f_002f3004] shrm r7.w, 4, r5.x, r11.w
877[66808001_403a603d] dp2acc.mixed.high r0.y, r15.y, r0.y, r14.z
878[669c0038_4030603d] dp2acc.mixed.high r14.x, r15.y, r14.x, r12.x
879[43900030_10250022] and.b r12.x, r8.z, c9.y
880[43900031_10250035] and.b r12.y, r13.y, c9.y
881[66810001_0001603e] dp2acc.mixed.low r0.y, r15.z, r0.z, r0.y
882[669c8038_0038603e] dp2acc.mixed.low r14.x, r15.z, r14.y, r14.x
883[66980021_0021603c] dp2acc.mixed.low r8.y, r15.x, r12.x, r8.y
884[64080410_002f3006] shrm r4.x, 6, r4.x, r11.w
885[66810002_4001603e] dp2acc.mixed.high r0.z, r15.z, r0.z, r0.y
886[200cc001_0000003c] mov.u32u32 r0.y, r15.x
887[669c8039_4038603e] dp2acc.mixed.high r14.y, r15.z, r14.y, r14.x
888[64110438_002f3002] shrm r14.x, 2, r8.z, r11.w
889[640a0414_002f3006] shrm r5.x, 6, r5.x, r11.w
890[668d000e_000e6001] dp2acc.mixed.low r3.z, r0.y, r6.z, r3.z
891[200cc001_0000003c] mov.u32u32 r0.y, r15.x
892[6698003c_4021603c] dp2acc.mixed.high r15.x, r15.x, r12.x, r8.y
893[669a0039_0039603f] dp2acc.mixed.low r14.y, r15.w, r13.x, r14.y
894[66880002_0002603f] dp2acc.mixed.low r0.z, r15.w, r4.x, r0.z
895[668d001a_400e6001] dp2acc.mixed.high r6.z, r0.y, r6.z, r3.z
896[669c003c_003c603d] dp2acc.mixed.low r15.x, r15.y, r14.x, r15.x
897[669a0034_4039603f] dp2acc.mixed.high r13.x, r15.w, r13.x, r14.y
898[64110439_002f3004] shrm r14.y, 4, r8.z, r11.w
899[668f001a_001a603d] dp2acc.mixed.low r6.z, r15.y, r7.z, r6.z
900[64110422_002f3006] shrm r8.z, 6, r8.z, r11.w
901[66880010_4002603f] dp2acc.mixed.high r4.x, r15.w, r4.x, r0.z
902[4390001b_10250015] and.b r6.w, r5.y, c9.y
903[668f001e_401a603d] dp2acc.mixed.high r7.z, r15.y, r7.z, r6.z
904[669c003d_403c603d] dp2acc.mixed.high r15.y, r15.y, r14.x, r15.x
905[4390000c_10250011] and.b r3.x, r4.y, c9.y
906[641a8401_002f3004] shrm r0.y, 4, r13.y, r11.w
907[668f801e_001e603e] dp2acc.mixed.low r7.z, r15.z, r7.w, r7.z
908[669c803d_003d603e] dp2acc.mixed.low r15.y, r15.z, r14.y, r15.y
909[6411841c_002f3002] shrm r7.x, 2, r8.w, r11.w
910[6408840f_002f3002] shrm r3.w, 2, r4.y, r11.w
911[668f801f_401e603e] dp2acc.mixed.high r7.w, r15.z, r7.w, r7.z
912[669c803e_403d603e] dp2acc.mixed.high r15.z, r15.z, r14.y, r15.y
913[c046003a_048b81a1] ldl.u32 r14.z, l[r11.z+208], 4
914[640a841a_002f3002] shrm r6.z, 2, r5.y, r11.w
915[43900032_10250036] and.b r12.z, r13.z, c9.y
916[668a001f_001f603f] dp2acc.mixed.low r7.w, r15.w, r5.x, r7.w
917[6691003e_003e603f] dp2acc.mixed.low r15.z, r15.w, r8.z, r15.z
918[64088418_002f3004] shrm r6.x, 4, r4.y, r11.w
919[6411841d_002f3004] shrm r7.y, 4, r8.w, r11.w
920[668a0014_401f603f] dp2acc.mixed.high r5.x, r15.w, r5.x, r7.w
921[c046001e_048b81c1] ldl.u32 r7.z, l[r11.z+224], 4
922[6691003f_403e603f] dp2acc.mixed.high r15.w, r15.w, r8.z, r15.z
923[641a843e_002f3002] shrm r15.z, 2, r13.y, r11.w
924[641a8435_002f3006] shrm r13.y, 6, r13.y, r11.w
925[64088411_002f3006] shrm r4.y, 6, r4.y, r11.w
926[641b0422_002f3002] shrm r8.z, 2, r13.z, r11.w
927[4390000d_10250012] and.b r3.y, r4.z, c9.y
928[64090426_002f3002] shrm r9.z, 2, r4.z, r11.w
929[640b042c_002f3002] shrm r11.x, 2, r5.z, r11.w
930[64120430_002f3002] shrm r12.x, 2, r9.x, r11.w
931[640b042d_002f3004] shrm r11.y, 4, r5.z, r11.w
932[66989034_0034603a] (ss)dp2acc.mixed.low r13.x, r14.z, r12.y, r13.x
933[200cc00b_0000003a] mov.u32u32 r2.w, r14.z
934[668d8014_0014603a] dp2acc.mixed.low r5.x, r14.z, r6.w, r5.x
935[200cc002_0000003d] mov.u32u32 r0.z, r15.y
936[66988031_4034603a] dp2acc.mixed.high r12.y, r14.z, r12.y, r13.x
937[66860010_0010600b] dp2acc.mixed.low r4.x, r2.w, r3.x, r4.x
938[200cc00b_0000003a] mov.u32u32 r2.w, r14.z
939[668d801b_4014603a] dp2acc.mixed.high r6.w, r14.z, r6.w, r5.x
940[669f0031_0031603b] dp2acc.mixed.low r12.y, r14.w, r15.z, r12.y
941[64090427_002f3004] shrm r9.w, 4, r4.z, r11.w
942[6686000c_4010600b] dp2acc.mixed.high r3.x, r2.w, r3.x, r4.x
943[668d001b_001b603b] dp2acc.mixed.low r6.w, r14.w, r6.z, r6.w
944[669f003e_4031603b] dp2acc.mixed.high r15.z, r14.w, r15.z, r12.y
945[43900031_10250023] and.b r12.y, r8.w, c9.y
946[6687800c_000c603b] dp2acc.mixed.low r3.x, r14.w, r3.w, r3.x
947[668d001a_401b603b] dp2acc.mixed.high r6.z, r14.w, r6.z, r6.w
948[6680803e_003e603c] dp2acc.mixed.low r15.z, r15.x, r0.y, r15.z
949[6698803f_003f603a] dp2acc.mixed.low r15.w, r14.z, r12.y, r15.w
950[6687800f_400c603b] dp2acc.mixed.high r3.w, r14.w, r3.w, r3.x
951[640a841b_002f3004] shrm r6.w, 4, r5.y, r11.w
952[66808001_403e603c] dp2acc.mixed.high r0.y, r15.x, r0.y, r15.z
953[6698803a_403f603a] dp2acc.mixed.high r14.z, r14.z, r12.y, r15.w
954[668c000f_000f603c] dp2acc.mixed.low r3.w, r15.x, r6.x, r3.w
955[668d801a_001a603c] dp2acc.mixed.low r6.z, r15.x, r6.w, r6.z
956[669a8001_00016002] dp2acc.mixed.low r0.y, r0.z, r13.y, r0.y
957[668e003a_003a603b] dp2acc.mixed.low r14.z, r14.w, r7.x, r14.z
958[200cc002_0000003d] mov.u32u32 r0.z, r15.y
959[64118423_002f3006] shrm r8.w, 6, r8.w, r11.w
960[640a8415_002f3006] shrm r5.y, 6, r5.y, r11.w
961[668e003b_403a603b] dp2acc.mixed.high r14.w, r14.w, r7.x, r14.z
962[669a8035_40016002] dp2acc.mixed.high r13.y, r0.z, r13.y, r0.y
963[668c0018_400f603c] dp2acc.mixed.high r6.x, r15.x, r6.x, r3.w
964[668d801b_401a603c] dp2acc.mixed.high r6.w, r15.x, r6.w, r6.z
965[668e803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r7.y, r14.w
966[66990035_0035601e] dp2acc.mixed.low r13.y, r7.z, r12.z, r13.y
967[200cc002_0000003d] mov.u32u32 r0.z, r15.y
968[66888018_0018603d] dp2acc.mixed.low r6.x, r15.y, r4.y, r6.x
969[668e803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r7.y, r14.w
970[66990032_4035601e] dp2acc.mixed.high r12.z, r7.z, r12.z, r13.y
971[668a801b_001b6002] dp2acc.mixed.low r6.w, r0.z, r5.y, r6.w
972[200cc002_0000003d] mov.u32u32 r0.z, r15.y
973[6691803c_003c603d] dp2acc.mixed.low r15.x, r15.y, r8.w, r15.x
974[66910032_0032601f] dp2acc.mixed.low r12.z, r7.w, r8.z, r12.z
975[4390001c_10250016] and.b r7.x, r5.z, c9.y
976[66888011_4018603d] dp2acc.mixed.high r4.y, r15.y, r4.y, r6.x
977[668a8015_401b6002] dp2acc.mixed.high r5.y, r0.z, r5.y, r6.w
978[66910022_4032601f] dp2acc.mixed.high r8.z, r7.w, r8.z, r12.z
979[6691803d_403c603d] dp2acc.mixed.high r15.y, r15.y, r8.w, r15.x
980[43900032_10250024] and.b r12.z, r9.x, c9.y
981[66868011_0011601e] dp2acc.mixed.low r4.y, r7.z, r3.y, r4.y
982[668e0015_0015601e] dp2acc.mixed.low r5.y, r7.z, r7.x, r5.y
983[641b0423_002f3004] shrm r8.w, 4, r13.z, r11.w
984[6699003d_003d601e] dp2acc.mixed.low r15.y, r7.z, r12.z, r15.y
985[6686800d_4011601e] dp2acc.mixed.high r3.y, r7.z, r3.y, r4.y
986[668e001c_4015601e] dp2acc.mixed.high r7.x, r7.z, r7.x, r5.y
987[66918022_00226020] dp2acc.mixed.low r8.z, r8.x, r8.w, r8.z
988[6699001e_403d601e] dp2acc.mixed.high r7.z, r7.z, r12.z, r15.y
989[c0460032_048b81e1] ldl.u32 r12.z, l[r11.z+240], 4
990[6693000d_000d601f] dp2acc.mixed.low r3.y, r7.w, r9.z, r3.y
991[6696001c_001c601f] dp2acc.mixed.low r7.x, r7.w, r11.x, r7.x
992[64120431_002f3004] shrm r12.y, 4, r9.x, r11.w
993[6698001e_001e601f] dp2acc.mixed.low r7.z, r7.w, r12.x, r7.z
994[641b0436_002f3006] shrm r13.z, 6, r13.z, r11.w
995[66918023_40226020] dp2acc.mixed.high r8.w, r8.x, r8.w, r8.z
996[66930026_400d601f] dp2acc.mixed.high r9.z, r7.w, r9.z, r3.y
997[6696002c_401c601f] dp2acc.mixed.high r11.x, r7.w, r11.x, r7.x
998[6698001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r12.x, r7.z
999[669b0023_00236021] dp2acc.mixed.low r8.w, r8.y, r13.z, r8.w
1000[66938026_00266020] dp2acc.mixed.low r9.z, r8.x, r9.w, r9.z
1001[6696802c_002c6020] dp2acc.mixed.low r11.x, r8.x, r11.y, r11.x
1002[6698801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r12.y, r7.w
1003[43900038_10250037] and.b r14.x, r13.w, c9.y
1004[64090412_002f3006] shrm r4.z, 6, r4.z, r11.w
1005[640b0416_002f3006] shrm r5.z, 6, r5.z, r11.w
1006[200cd001_00000032] (ss)mov.u32u32 r0.y, r12.z
1007[64120424_002f3006] shrm r9.x, 6, r9.x, r11.w
1008[669b0036_40236021] dp2acc.mixed.high r13.z, r8.y, r13.z, r8.w
1009[66938027_40266020] dp2acc.mixed.high r9.w, r8.x, r9.w, r9.z
1010[6696802d_402c6020] dp2acc.mixed.high r11.y, r8.x, r11.y, r11.x
1011[66988020_401f6020] dp2acc.mixed.high r8.x, r8.x, r12.y, r7.w
1012[669c0036_00366001] dp2acc.mixed.low r13.z, r0.y, r14.x, r13.z
1013[66890027_00276021] dp2acc.mixed.low r9.w, r8.y, r4.z, r9.w
1014[668b002d_002d6021] dp2acc.mixed.low r11.y, r8.y, r5.z, r11.y
1015[66920020_00206021] dp2acc.mixed.low r8.x, r8.y, r9.x, r8.x
1016[200cc001_00000032] mov.u32u32 r0.y, r12.z
1017[4390000e_10250013] and.b r3.z, r4.w, c9.y
1018[4390003f_10250025] and.b r15.w, r9.y, c9.y
1019[4390001d_10250017] and.b r7.y, r5.w, c9.y
1020[66890012_40276021] dp2acc.mixed.high r4.z, r8.y, r4.z, r9.w
1021[668b0016_402d6021] dp2acc.mixed.high r5.z, r8.y, r5.z, r11.y
1022[669c0038_40366001] dp2acc.mixed.high r14.x, r0.y, r14.x, r13.z
1023[66920021_40206021] dp2acc.mixed.high r8.y, r8.y, r9.x, r8.x
1024[200cc001_00000032] mov.u32u32 r0.y, r12.z
1025[668e8016_00166032] dp2acc.mixed.low r5.z, r12.z, r7.y, r5.z
1026[641b8439_002f3002] shrm r14.y, 2, r13.w, r11.w
1027[669f8021_00216032] dp2acc.mixed.low r8.y, r12.z, r15.w, r8.y
1028[66870012_00126001] dp2acc.mixed.low r4.z, r0.y, r3.z, r4.z
1029[200cc001_00000032] mov.u32u32 r0.y, r12.z
1030[6409843b_002f3002] shrm r14.w, 2, r4.w, r11.w
1031[640b843d_002f3002] shrm r15.y, 2, r5.w, r11.w
1032[200cc002_00000033] mov.u32u32 r0.z, r12.w
1033[668e801d_40166032] dp2acc.mixed.high r7.y, r12.z, r7.y, r5.z
1034[6687000e_40126001] dp2acc.mixed.high r3.z, r0.y, r3.z, r4.z
1035[669f8032_40216032] dp2acc.mixed.high r12.z, r12.z, r15.w, r8.y
1036[64128401_002f3002] shrm r0.y, 2, r9.y, r11.w
1037[669c8038_00386033] dp2acc.mixed.low r14.x, r12.w, r14.y, r14.x
1038[669e801d_001d6002] dp2acc.mixed.low r7.y, r0.z, r15.y, r7.y
1039[669d800e_000e6033] dp2acc.mixed.low r3.z, r12.w, r14.w, r3.z
1040[66808032_00326033] dp2acc.mixed.low r12.z, r12.w, r0.y, r12.z
1041[200cc002_00000033] mov.u32u32 r0.z, r12.w
1042[640b843e_002f3004] shrm r15.z, 4, r5.w, r11.w
1043[641b843a_002f3004] shrm r14.z, 4, r13.w, r11.w
1044[6409843c_002f3004] shrm r15.x, 4, r4.w, r11.w
1045[669c8039_40386033] dp2acc.mixed.high r14.y, r12.w, r14.y, r14.x
1046[669d803b_400e6033] dp2acc.mixed.high r14.w, r12.w, r14.w, r3.z
1047[669e803d_401d6002] dp2acc.mixed.high r15.y, r0.z, r15.y, r7.y
1048[66808033_40326033] dp2acc.mixed.high r12.w, r12.w, r0.y, r12.z
1049[64128402_002f3004] shrm r0.z, 4, r9.y, r11.w
1050[669d0039_00396034] dp2acc.mixed.low r14.y, r13.x, r14.z, r14.y
1051[669e003b_003b6034] dp2acc.mixed.low r14.w, r13.x, r15.x, r14.w
1052[669f003d_003d6034] dp2acc.mixed.low r15.y, r13.x, r15.z, r15.y
1053[66810033_00336034] dp2acc.mixed.low r12.w, r13.x, r0.z, r12.w
1054[640b8417_002f3006] shrm r5.w, 6, r5.w, r11.w
1055[641b8437_002f3006] shrm r13.w, 6, r13.w, r11.w
1056[64098413_002f3006] shrm r4.w, 6, r4.w, r11.w
1057[64128425_002f3006] shrm r9.y, 6, r9.y, r11.w
1058[669d003a_40396034] dp2acc.mixed.high r14.z, r13.x, r14.z, r14.y
1059[669e003c_403b6034] dp2acc.mixed.high r15.x, r13.x, r15.x, r14.w
1060[669f003e_403d6034] dp2acc.mixed.high r15.z, r13.x, r15.z, r15.y
1061[66810034_40336034] dp2acc.mixed.high r13.x, r13.x, r0.z, r12.w
1062[669b803a_003a6035] dp2acc.mixed.low r14.z, r13.y, r13.w, r14.z
1063[6689803c_003c6035] dp2acc.mixed.low r15.x, r13.y, r4.w, r15.x
1064[668b803e_003e6035] dp2acc.mixed.low r15.z, r13.y, r5.w, r15.z
1065[66928034_00346035] dp2acc.mixed.low r13.x, r13.y, r9.y, r13.x
1066[669b8037_403a6035] dp2acc.mixed.high r13.w, r13.y, r13.w, r14.z
1067[66898013_403c6035] dp2acc.mixed.high r4.w, r13.y, r4.w, r15.x
1068[668b8017_403e6035] dp2acc.mixed.high r5.w, r13.y, r5.w, r15.z
1069[66928035_40346035] dp2acc.mixed.high r13.y, r13.y, r9.y, r13.x
1070[42500037_00190037] sub.u r13.w, r13.w, r6.y
1071[42500013_00190013] sub.u r4.w, r4.w, r6.y
1072[42500017_00190017] sub.u r5.w, r5.w, r6.y
1073[42500035_00190035] sub.u r13.y, r13.y, r6.y
1074[20144037_00000037] cov.s32f32 r13.w, r13.w
1075[20144013_00000013] cov.s32f32 r4.w, r4.w
1076[20144017_00000017] cov.s32f32 r5.w, r5.w
1077[20144035_00000035] cov.s32f32 r13.y, r13.y
1078[6394000a_000a0037] mad.f32 r2.z, r13.w, r10.x, r2.z
1079[63948009_00090013] mad.f32 r2.y, r4.w, r10.y, r2.y
1080[63950008_00080017] mad.f32 r2.x, r5.w, r10.z, r2.x
1081[63958007_00070035] mad.f32 r1.w, r13.y, r10.w, r1.w
1082[01000000_fffffc36] jump #l112
1083[4a1000c4_201000c4] l1083:
1083[4a1000c4_201000c4] (jp)add.u r49.x, r49.x, 16
1084[01000000_fffffbd6] jump #l18
1085[06820000_00000000] l1085:
1085[06820000_00000000] predt
1086[202cc003_00000006] mov.u32u32 r0.w, c1.z
1087[202cc004_00000007] mov.u32u32 r1.x, c1.w
1088[00000500_00000000] (rpt5)nop
1089[c0d60705_01802014] stg.a.u32 g[r0.w+(r1.y<<4)], r2.z, 1
1090[07820000_00000000] prede
1091[00000600_00000000] (rpt6)nop
1092[4210100a_20010006] (ss)add.u r2.z, r1.z, 1
1093[4210000b_20020006] add.u r2.w, r1.z, 2
1094[4210080c_20030006] (nop1) add.u r3.x, r1.z, 3
1095[43100a0a_0006000a] (rpt2)max.u r2.z, (r)r2.z, r1.z
1096[00000000_00000000] nop
1097[429808f8_100a000a] (nop3) cmps.u.lt p0.x, r2.z, c2.z
1098[00000200_00000000] (rpt2)nop
1099[06820000_00000000] predt
1100[202cc00d_00000006] mov.u32u32 r3.y, c1.z
1101[202cc00e_00000007] mov.u32u32 r3.z, c1.w
1102[00000500_00000000] (rpt5)nop
1103[c0d61b05_01802212] stg.a.u32 g[r3.y+(((r1.y<<2)+1)<<2)], r2.y, 1
1104[07820000_00000000] prede
1105[00000600_00000000] (rpt6)nop
1106[429808f8_100a000b] (nop3) cmps.u.lt p0.x, r2.w, c2.z
1107[00000200_00000000] (rpt2)nop
1108[06820000_00000000] predt
1109[202cc00f_00000006] mov.u32u32 r3.w, c1.z
1110[202cc010_00000007] mov.u32u32 r4.x, c1.w
1111[00000500_00000000] (rpt5)nop
1112[c0d61f05_01802410] stg.a.u32 g[r3.w+(((r1.y<<2)+2)<<2)], r2.x, 1
1113[07820000_00000000] prede
1114[00000600_00000000] (rpt6)nop
1115[429808f8_100a000c] (nop3) cmps.u.lt p0.x, r3.x, c2.z
1116[00000200_00000000] (rpt2)nop
1117[06820000_00000000] predt
1118[202cc011_00000006] mov.u32u32 r4.y, c1.z
1119[202cc012_00000007] mov.u32u32 r4.z, c1.w
1120[00000500_00000000] (rpt5)nop
1121[c0d62305_0180260e] stg.a.u32 g[r4.y+(((r1.y<<2)+3)<<2)], r1.w, 1
1122[07820000_00000000] prede
1123[00000600_00000000] (rpt6)nop
1124[03000000_00000000] end
1125[00000000_00000000] nop
1126[00000000_00000000] nop
1127[00000000_00000000] nop
1128[00000000_00000000] nop
1129[00000000_00000000] nop
1130[00000000_00000000] nop
1131[00000000_00000000] nop
1132[00000000_00000000] nop
1133[00000000_00000000] nop
1134[00000000_00000000] nop
1135[00000000_00000000] nop
