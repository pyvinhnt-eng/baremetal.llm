  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[46f000c3_2002100b] shr.b r48.w, c2.w, 2
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[204cc0c4_00000000] mov.u32u32 r49.x, 0
  8[20244003_0000000a] mov.f32f32 r0.w, c2.z
  9[204cc004_00000000] mov.u32u32 r1.x, 0
 10[204cc007_00000000] mov.u32u32 r1.w, 0
 11[204cc00a_00000000] mov.u32u32 r2.z, 0
 12[204cc009_00000000] mov.u32u32 r2.y, 0
 13[204cc008_00000000] mov.u32u32 r2.x, 0
 14[42181805_000000c0] (ss)(nop3) add.u r1.y, r48.x, r0.x
 15[46d00006_20020005] shl.b r1.z, r1.y, 2
 16[42180005_00051010] (nop2) add.u r1.y, c4.x, r1.y
 17[429000f8_100c0006] cmps.u.lt p0.x, r1.z, c3.x
 18[429340ca_100a00c4] l18:
 18[429340ca_100a00c4] cmps.u.ge hr50.z, r49.x, c2.z
 19[42ad18f9_200000ca] (ss)(nop3) cmps.s.ne p0.y, hr50.z, h(0)
 20[00000200_00000000] (rpt2)nop
 21[00a00000_000000d4] br p0.y, #l233
 22[425000c6_00c4100a] sub.u r49.z, c2.z, r49.x
 23[42d000c6_00c62020] min.u r49.z, 32, r49.z
 24[e09a0000_00000000] fence.r.w
 25[300cd00b_00000000] (sy)(ss)mov.u32u32 r2.w, r0.x
 26[e0420000_00000000] bar.g
 27[10001000_00000000] (sy)(ss)nop
 28[465808c7_200300c6] l28:
 28[465808c7_200300c6] (nop3) mull.u r49.w, r49.z, 3
 29[00000200_00000000] (rpt2)nop
 30[429b18f9_00c7000b] (ss)(nop3) cmps.u.ge p0.y, r2.w, r49.w
 31[00000200_00000000] (rpt2)nop
 32[00a00000_0000002d] br p0.y, #l77
 33[4390000c_1022000b] and.b r3.x, r2.w, c8.z
 34[46f8000d_2010000b] (nop2) shr.b r3.y, r2.w, 16
 35[4650000e_1023000c] mull.u r3.z, r3.x, c8.w
 36[46500010_1023000d] mull.u r4.x, r3.y, c8.w
 37[4650000f_1021000c] mull.u r3.w, r3.x, c8.y
 38[46500011_1021000d] mull.u r4.y, r3.y, c8.y
 39[46f8080e_2010000e] (nop3) shr.b r3.z, r3.z, 16
 40[42180810_000e0010] (nop3) add.u r4.x, r4.x, r3.z
 41[43900012_10220010] and.b r4.z, r4.x, c8.z
 42[46f80010_20100010] (nop2) shr.b r4.x, r4.x, 16
 43[4218080f_0012000f] (nop3) add.u r3.w, r3.w, r4.z
 44[46f8080f_2010000f] (nop3) shr.b r3.w, r3.w, 16
 45[4218080f_0010000f] (nop3) add.u r3.w, r3.w, r4.x
 46[42180811_000f0011] (nop3) add.u r4.y, r4.y, r3.w
 47[46f80811_20010011] (nop3) shr.b r4.y, r4.y, 1
 48[46500813_20030011] (nop1) mull.u r4.w, r4.y, 3
 49[61888013_00131020] madsh.m16 r4.w, c8.x, r4.y, r4.w
 50[42180011_001100c4] (nop2) add.u r4.y, r49.x, r4.y
 51[42580813_0013000b] (nop3) sub.u r4.w, r2.w, r4.w
 52[429808f8_20020013] (nop3) cmps.u.lt p0.x, r4.w, 2
 53[00000200_00000000] (rpt2)nop
 54[06820000_00000000] predt
 55[46d00011_20010011] shl.b r4.y, r4.y, 1
 56[202cc014_00000006] mov.u32u32 r5.x, c1.z
 57[202cc015_00000007] mov.u32u32 r5.y, c1.w
 58[00000000_00000000] nop
 59[42180811_00130011] (nop3) add.u r4.y, r4.y, r4.w
 60[00000200_00000000] (rpt2)nop
 61[c0060016_04c52023] ldg.a.u32 r5.z, g[r5.x+(r4.y<<4)], 4
 62[07020000_00000000] predf
 63[202cc01a_00000004] mov.u32u32 r6.z, c1.x
 64[202cc01b_00000005] mov.u32u32 r6.w, c1.y
 65[204cc019_00000000] mov.u32u32 r6.y, 0
 66[204cc018_00000000] mov.u32u32 r6.x, 0
 67[00000300_00000000] (rpt3)nop
 68[c0060016_02c69023] ldg.a.u32 r5.z, g[r6.z+(r4.y<<3)], 2
 69[07820000_00000000] prede
 70[00000600_00000000] (rpt6)nop
 71[46d0001c_2004000b] shl.b r7.x, r2.w, 4
 72[429000f8_100c0006] cmps.u.lt p0.x, r1.z, c3.x
 73[4218080b_2040000b] (nop3) add.u r2.w, r2.w, 64
 74[00000000_00000000] nop
 75[d1063900_0480002c] (sy)stl.u32 l[r7.x], r5.z, 4
 76[01000000_ffffffd0] jump #l28
 77[280cc0c8_000000c4] l77:
 77[280cc0c8_000000c4] (jp)mov.u32u32 r50.x, r49.x
 78[e09a0000_00000000] fence.r.w
 79[f0421000_00000000] (sy)(ss)bar.g
 80[10001000_00000000] (sy)(ss)nop
 81[421000c9_00c600c4] l81:
 81[421000c9_00c600c4] add.u r50.y, r49.x, r49.z
 82[429040d4_00c900c8] cmps.u.lt hr53.x, r50.x, r50.y
 83[42ad18f9_200000d4] (ss)(nop3) cmps.s.ne p0.y, hr53.x, h(0)
 84[00000200_00000000] (rpt2)nop
 85[00906020_00000092] brao !p0.x, !p0.y, #l231
 86[425000cb_00c400c8] sub.u r50.w, r50.x, r49.x
 87[46f000cc_201000cb] shr.b r51.x, r50.w, 16
 88[465000cc_00cc2030] mull.u r51.x, 48, r51.x
 89[465000cb_203000cb] mull.u r50.w, r50.w, 48
 90[46d000cc_201000cc] shl.b r51.x, r51.x, 16
 91[421000cc_00cb00cc] add.u r51.x, r51.x, r50.w
 92[4650001d_100a0005] mull.u r7.y, r1.y, c2.z
 93[202cc01e_00000000] mov.u32u32 r7.z, c0.x
 94[6181801d_001d0005] madsh.m16 r7.y, r1.y, r0.w, r7.y
 95[202cc01f_00000001] mov.u32u32 r7.w, c0.y
 96[6182801d_001d100a] madsh.m16 r7.y, c2.z, r1.y, r7.y
 97[202cc001_00000002] mov.u32u32 r0.y, c0.z
 98[202cc002_00000003] mov.u32u32 r0.z, c0.w
 99[200cd00b_000000cc] (ss)mov.u32u32 r2.w, r51.x
100[4210001d_00c8001d] add.u r7.y, r7.y, r50.x
101[421000c8_200100c8] add.u r50.x, r50.x, 1
102[204cc00c_0f0f0f0f] mov.u32u32 r3.x, 0xf0f0f0f
103[00000400_00000000] (rpt4)nop
104[c0060020_04c7a03b] ldg.a.u32 r8.x, g[r7.z+(r7.y<<4)], 4
105[c0460010_0482c001] ldl.u32 r4.x, l[r2.w], 4
106[c0460014_0482c021] ldl.u32 r5.x, l[r2.w+16], 4
107[c0460018_0282c041] ldl.u32 r6.x, l[r2.w+32], 2
108[46d0101d_2004001d] (ss)shl.b r7.y, r7.y, 4
109[200cc00b_00000010] mov.u32u32 r2.w, r4.x
110[46d00819_20030019] (nop1) shl.b r6.y, r6.y, 3
111[4210000d_2004001d] add.u r3.y, r7.y, 4
112[4210000e_2008001d] add.u r3.z, r7.y, 8
113[4210000f_200c001d] add.u r3.w, r7.y, 12
114[c006001a_04c0403b] ldg.a.u32 r6.z, g[r0.y+(r7.y<<2)], 4
115[5390091e_1024001a] (sy)(rpt1)and.b r7.z, (r)r6.z, c9.x
116[40700920_00180020] (rpt1)mul.f r8.x, (r)r8.x, r6.x
117[668f000b_0004600b] dp2acc.mixed.low r2.w, r2.w, r7.z, r1.x
118[40700922_00180022] (rpt1)mul.f r8.z, (r)r8.z, r6.x
119[43900018_1024001c] and.b r6.x, r7.x, c9.x
120[668f001e_400b6010] dp2acc.mixed.high r7.z, r4.x, r7.z, r2.w
121[640d041a_000c3004] shrm r6.z, 4, r6.z, r3.x
122[200cc00b_00000014] mov.u32u32 r2.w, r5.x
123[640d841b_000c3004] shrm r6.w, 4, r6.w, r3.x
124[668f801e_001e6011] dp2acc.mixed.low r7.z, r4.y, r7.w, r7.z
125[640e041c_000cb004] (nop2) shrm r7.x, 4, r7.x, r3.x
126[668f801f_401e6011] dp2acc.mixed.high r7.w, r4.y, r7.w, r7.z
127[4390001e_1024001d] and.b r7.z, r7.y, c9.x
128[640e8c1d_000c3004] (nop1) shrm r7.y, 4, r7.y, r3.x
129[668c081f_001fe012] (nop3) dp2acc.mixed.low r7.w, r4.z, r6.x, r7.w
130[668c0818_401fe012] (nop3) dp2acc.mixed.high r6.x, r4.z, r6.x, r7.w
131[668f0818_0018e013] (nop3) dp2acc.mixed.low r6.x, r4.w, r7.z, r6.x
132[668f081e_4018e013] (nop3) dp2acc.mixed.high r7.z, r4.w, r7.z, r6.x
133[668d001e_001e600b] dp2acc.mixed.low r7.z, r2.w, r6.z, r7.z
134[200cc00b_00000014] mov.u32u32 r2.w, r5.x
135[00000200_00000000] (rpt2)nop
136[668d001a_401e600b] dp2acc.mixed.high r6.z, r2.w, r6.z, r7.z
137[200cc00b_00000010] mov.u32u32 r2.w, r4.x
138[00000100_00000000] (rpt1)nop
139[668d881a_001ae015] (nop3) dp2acc.mixed.low r6.z, r5.y, r6.w, r6.z
140[668d881b_401ae015] (nop3) dp2acc.mixed.high r6.w, r5.y, r6.w, r6.z
141[668e081b_001be016] (nop3) dp2acc.mixed.low r6.w, r5.z, r7.x, r6.w
142[668e081c_401be016] (nop3) dp2acc.mixed.high r7.x, r5.z, r7.x, r6.w
143[668e881c_001ce017] (nop3) dp2acc.mixed.low r7.x, r5.w, r7.y, r7.x
144[668e881d_401ce017] (nop3) dp2acc.mixed.high r7.y, r5.w, r7.y, r7.x
145[4258081d_0019001d] (nop3) sub.u r7.y, r7.y, r6.y
146[2014401d_0000001d] cov.s32f32 r7.y, r7.y
147[00000200_00000000] (rpt2)nop
148[6390000a_000a001d] mad.f32 r2.z, r7.y, r8.x, r2.z
149[c006001a_04c0401b] ldg.a.u32 r6.z, g[r0.y+(r3.y<<2)], 4
150[5390091e_1024001a] (sy)(rpt1)and.b r7.z, (r)r6.z, c9.x
151[640d051a_000cb004] (rpt1)shrm r6.z, 4, (r)r6.z, r3.x
152[668f0020_0004600b] dp2acc.mixed.low r8.x, r2.w, r7.z, r1.x
153[200cc00b_00000010] mov.u32u32 r2.w, r4.x
154[00000200_00000000] (rpt2)nop
155[668f001e_4020600b] dp2acc.mixed.high r7.z, r2.w, r7.z, r8.x
156[43900020_1024001c] and.b r8.x, r7.x, c9.x
157[4390000b_1024001d] and.b r2.w, r7.y, c9.x
158[640e041c_000c3004] shrm r7.x, 4, r7.x, r3.x
159[668f801e_001e6011] dp2acc.mixed.low r7.z, r4.y, r7.w, r7.z
160[640e841d_000cb004] (nop2) shrm r7.y, 4, r7.y, r3.x
161[668f881f_401ee011] (nop3) dp2acc.mixed.high r7.w, r4.y, r7.w, r7.z
162[6690081f_001fe012] (nop3) dp2acc.mixed.low r7.w, r4.z, r8.x, r7.w
163[66900820_401fe012] (nop3) dp2acc.mixed.high r8.x, r4.z, r8.x, r7.w
164[66858820_0020e013] (nop3) dp2acc.mixed.low r8.x, r4.w, r2.w, r8.x
165[6685880b_4020e013] (nop3) dp2acc.mixed.high r2.w, r4.w, r2.w, r8.x
166[668d080b_000be014] (nop3) dp2acc.mixed.low r2.w, r5.x, r6.z, r2.w
167[668d001a_400b6014] dp2acc.mixed.high r6.z, r5.x, r6.z, r2.w
168[200cc00b_00000010] mov.u32u32 r2.w, r4.x
169[00000100_00000000] (rpt1)nop
170[668d881a_001ae015] (nop3) dp2acc.mixed.low r6.z, r5.y, r6.w, r6.z
171[668d881b_401ae015] (nop3) dp2acc.mixed.high r6.w, r5.y, r6.w, r6.z
172[668e081b_001be016] (nop3) dp2acc.mixed.low r6.w, r5.z, r7.x, r6.w
173[668e081c_401be016] (nop3) dp2acc.mixed.high r7.x, r5.z, r7.x, r6.w
174[668e881c_001ce017] (nop3) dp2acc.mixed.low r7.x, r5.w, r7.y, r7.x
175[668e881d_401ce017] (nop3) dp2acc.mixed.high r7.y, r5.w, r7.y, r7.x
176[4258081d_0019001d] (nop3) sub.u r7.y, r7.y, r6.y
177[2014401d_0000001d] cov.s32f32 r7.y, r7.y
178[00000200_00000000] (rpt2)nop
179[63908009_0009001d] mad.f32 r2.y, r7.y, r8.y, r2.y
180[c006001a_04c0401d] ldg.a.u32 r6.z, g[r0.y+(r3.z<<2)], 4
181[53900b1e_1024001a] (sy)(rpt3)and.b r7.z, (r)r6.z, c9.x
182[668f000b_0004600b] dp2acc.mixed.low r2.w, r2.w, r7.z, r1.x
183[640d061a_000cb004] (rpt2)shrm r6.z, 4, (r)r6.z, r3.x
184[668f001e_400b6010] dp2acc.mixed.high r7.z, r4.x, r7.z, r2.w
185[640e841d_000cb004] (nop2) shrm r7.y, 4, r7.y, r3.x
186[668f881e_001ee011] (nop3) dp2acc.mixed.low r7.z, r4.y, r7.w, r7.z
187[668f881f_401ee011] (nop3) dp2acc.mixed.high r7.w, r4.y, r7.w, r7.z
188[6690081f_001fe012] (nop3) dp2acc.mixed.low r7.w, r4.z, r8.x, r7.w
189[66900820_401fe012] (nop3) dp2acc.mixed.high r8.x, r4.z, r8.x, r7.w
190[66908820_0020e013] (nop3) dp2acc.mixed.low r8.x, r4.w, r8.y, r8.x
191[66908821_4020e013] (nop3) dp2acc.mixed.high r8.y, r4.w, r8.y, r8.x
192[668d0821_0021e014] (nop3) dp2acc.mixed.low r8.y, r5.x, r6.z, r8.y
193[668d081a_4021e014] (nop3) dp2acc.mixed.high r6.z, r5.x, r6.z, r8.y
194[668d881a_001ae015] (nop3) dp2acc.mixed.low r6.z, r5.y, r6.w, r6.z
195[668d881b_401ae015] (nop3) dp2acc.mixed.high r6.w, r5.y, r6.w, r6.z
196[668e081b_001be016] (nop3) dp2acc.mixed.low r6.w, r5.z, r7.x, r6.w
197[668e081c_401be016] (nop3) dp2acc.mixed.high r7.x, r5.z, r7.x, r6.w
198[668e881c_001ce017] (nop3) dp2acc.mixed.low r7.x, r5.w, r7.y, r7.x
199[668e881d_401ce017] (nop3) dp2acc.mixed.high r7.y, r5.w, r7.y, r7.x
200[4258081d_0019001d] (nop3) sub.u r7.y, r7.y, r6.y
201[2014401d_0000001d] cov.s32f32 r7.y, r7.y
202[00000200_00000000] (rpt2)nop
203[63910008_0008001d] mad.f32 r2.x, r7.y, r8.z, r2.x
204[c006001a_04c0401f] ldg.a.u32 r6.z, g[r0.y+(r3.w<<2)], 4
205[200cd001_00000010] (ss)mov.u32u32 r0.y, r4.x
206[53900b1e_1024001a] (sy)(rpt3)and.b r7.z, (r)r6.z, c9.x
207[668f0022_00046001] dp2acc.mixed.low r8.z, r0.y, r7.z, r1.x
208[200cc001_00000010] mov.u32u32 r0.y, r4.x
209[640d061a_000cb004] (rpt2)shrm r6.z, 4, (r)r6.z, r3.x
210[668f0010_40226001] dp2acc.mixed.high r4.x, r0.y, r7.z, r8.z
211[640e840c_000cb004] (nop2) shrm r3.x, 4, r7.y, r3.x
212[668f8810_0010e011] (nop3) dp2acc.mixed.low r4.x, r4.y, r7.w, r4.x
213[668f8811_4010e011] (nop3) dp2acc.mixed.high r4.y, r4.y, r7.w, r4.x
214[66900811_0011e012] (nop3) dp2acc.mixed.low r4.y, r4.z, r8.x, r4.y
215[66900812_4011e012] (nop3) dp2acc.mixed.high r4.z, r4.z, r8.x, r4.y
216[66908812_0012e013] (nop3) dp2acc.mixed.low r4.z, r4.w, r8.y, r4.z
217[66908813_4012e013] (nop3) dp2acc.mixed.high r4.w, r4.w, r8.y, r4.z
218[668d0813_0013e014] (nop3) dp2acc.mixed.low r4.w, r5.x, r6.z, r4.w
219[668d0814_4013e014] (nop3) dp2acc.mixed.high r5.x, r5.x, r6.z, r4.w
220[668d8814_0014e015] (nop3) dp2acc.mixed.low r5.x, r5.y, r6.w, r5.x
221[668d8815_4014e015] (nop3) dp2acc.mixed.high r5.y, r5.y, r6.w, r5.x
222[668e0815_0015e016] (nop3) dp2acc.mixed.low r5.y, r5.z, r7.x, r5.y
223[668e0816_4015e016] (nop3) dp2acc.mixed.high r5.z, r5.z, r7.x, r5.y
224[66860816_0016e017] (nop3) dp2acc.mixed.low r5.z, r5.w, r3.x, r5.z
225[66860817_4016e017] (nop3) dp2acc.mixed.high r5.w, r5.w, r3.x, r5.z
226[42580817_00190017] (nop3) sub.u r5.w, r5.w, r6.y
227[20144017_00000017] cov.s32f32 r5.w, r5.w
228[00000200_00000000] (rpt2)nop
229[63918007_00070017] mad.f32 r1.w, r5.w, r8.w, r1.w
230[01000000_ffffff6b] jump #l81
231[4a1000c4_202000c4] l231:
231[4a1000c4_202000c4] (jp)add.u r49.x, r49.x, 32
232[01000000_ffffff2a] jump #l18
233[06820000_00000000] l233:
233[06820000_00000000] predt
234[202cc000_00000008] mov.u32u32 r0.x, c2.x
235[202cc001_00000009] mov.u32u32 r0.y, c2.y
236[00000500_00000000] (rpt5)nop
237[c0d60105_01802014] stg.a.u32 g[r0.x+(r1.y<<4)], r2.z, 1
238[07820000_00000000] prede
239[00000600_00000000] (rpt6)nop
240[42100002_20010006] add.u r0.z, r1.z, 1
241[42100003_20020006] add.u r0.w, r1.z, 2
242[42100804_20030006] (nop1) add.u r1.x, r1.z, 3
243[43100a02_00060002] (rpt2)max.u r0.z, (r)r0.z, r1.z
244[00000000_00000000] nop
245[429808f8_100c0002] (nop3) cmps.u.lt p0.x, r0.z, c3.x
246[00000200_00000000] (rpt2)nop
247[06820000_00000000] predt
248[202cd00a_00000008] (ss)mov.u32u32 r2.z, c2.x
249[202cc00b_00000009] mov.u32u32 r2.w, c2.y
250[00000500_00000000] (rpt5)nop
251[c0d61505_01802212] stg.a.u32 g[r2.z+(((r1.y<<2)+1)<<2)], r2.y, 1
252[07820000_00000000] prede
253[00000600_00000000] (rpt6)nop
254[429808f8_100c0003] (nop3) cmps.u.lt p0.x, r0.w, c3.x
255[00000200_00000000] (rpt2)nop
256[06820000_00000000] predt
257[202cc00c_00000008] mov.u32u32 r3.x, c2.x
258[202cc00d_00000009] mov.u32u32 r3.y, c2.y
259[00000500_00000000] (rpt5)nop
260[c0d61905_01802410] stg.a.u32 g[r3.x+(((r1.y<<2)+2)<<2)], r2.x, 1
261[07820000_00000000] prede
262[00000600_00000000] (rpt6)nop
263[429808f8_100c0004] (nop3) cmps.u.lt p0.x, r1.x, c3.x
264[00000200_00000000] (rpt2)nop
265[06820000_00000000] predt
266[202cc00e_00000008] mov.u32u32 r3.z, c2.x
267[202cc00f_00000009] mov.u32u32 r3.w, c2.y
268[00000500_00000000] (rpt5)nop
269[c0d61d05_0180260e] stg.a.u32 g[r3.z+(((r1.y<<2)+3)<<2)], r1.w, 1
270[07820000_00000000] prede
271[00000600_00000000] (rpt6)nop
272[03000000_00000000] end
273[00000000_00000000] nop
274[00000000_00000000] nop
275[00000000_00000000] nop
276[00000000_00000000] nop
277[00000000_00000000] nop
278[00000000_00000000] nop
279[00000000_00000000] nop
280[00000000_00000000] nop
281[00000000_00000000] nop
282[00000000_00000000] nop
283[00000000_00000000] nop
284[00000000_00000000] nop
285[00000000_00000000] nop
286[00000000_00000000] nop
287[00000000_00000000] nop
