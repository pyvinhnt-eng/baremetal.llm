  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[421000c3_27ff100d] add.u r48.w, c3.y, -1
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[46d000c1_200200c1] shl.b r48.y, r48.y, 2
  8[429340c8_100d00c1] cmps.u.ge hr50.x, r48.y, c3.y
  9[20244003_0000000a] mov.f32f32 r0.w, c2.z
 10[204cc004_00000000] mov.u32u32 r1.x, 0
 11[42101000_000000c0] (ss)add.u r0.x, r48.x, r0.x
 12[42ad00f9_200000c8] (nop2) cmps.s.ne p0.y, hr50.x, h(0)
 13[429b08f8_100c0000] (nop3) cmps.u.ge p0.x, r0.x, c3.x
 14[00000200_00000000] (rpt2)nop
 15[00a00020_0000011a] brao p0.y, p0.x, #l297
 16[421000c5_200100c1] add.u r49.y, r48.y, 1
 17[421000c6_200200c1] add.u r49.z, r48.y, 2
 18[421000c7_200300c1] add.u r49.w, r48.y, 3
 19[204cc0cb_00000000] mov.u32u32 r50.w, 0
 20[42d00ac8_101000c5] (rpt2)min.u r50.x, (r)r49.y, c4.x
 21[42100000_0000100b] add.u r0.x, c2.w, r0.x
 22[204cc005_00000000] mov.u32u32 r1.y, 0
 23[204cc008_00000000] mov.u32u32 r2.x, 0
 24[204cc007_00000000] mov.u32u32 r1.w, 0
 25[204cc006_00000000] mov.u32u32 r1.z, 0
 26[429340d8_100a00cb] l26:
 26[429340d8_100a00cb] cmps.u.ge hr54.x, r50.w, c2.z
 27[42ad18f8_200000d8] (ss)(nop3) cmps.s.ne p0.x, hr54.x, h(0)
 28[00000200_00000000] (rpt2)nop
 29[00800000_000000c9] br p0.x, #l230
 30[46f000cd_2010100a] shr.b r51.y, c2.z, 16
 31[465000ce_100a00c1] mull.u r51.z, r48.y, c2.z
 32[46f000cf_201000c1] shr.b r51.w, r48.y, 16
 33[465000cd_00cd00c1] mull.u r51.y, r48.y, r51.y
 34[465000cf_00cf100a] mull.u r51.w, c2.z, r51.w
 35[46d000cd_201000cd] shl.b r51.y, r51.y, 16
 36[46d000cf_201000cf] shl.b r51.w, r51.w, 16
 37[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
 38[421000cf_00cd00cf] add.u r51.w, r51.w, r51.y
 39[421000cf_00cb00cf] add.u r51.w, r51.w, r50.w
 40[46f000d0_2010100a] shr.b r52.x, c2.z, 16
 41[46f000d2_2010100a] shr.b r52.z, c2.z, 16
 42[465000d9_100a00c8] mull.u r54.y, r50.x, c2.z
 43[46f000c2_201000c8] shr.b r48.z, r50.x, 16
 44[465000d3_00d000c8] mull.u r52.w, r50.x, r52.x
 45[465000d5_00d200ca] mull.u r53.y, r50.z, r52.z
 46[465000cc_00c2100a] mull.u r51.x, c2.z, r48.z
 47[46d000d6_201000d3] shl.b r53.z, r52.w, 16
 48[46d000d8_201000d5] shl.b r54.x, r53.y, 16
 49[421000dc_00d900d6] add.u r55.x, r53.z, r54.y
 50[465000db_100a00ca] mull.u r54.w, r50.z, c2.z
 51[421000de_00db00d8] add.u r55.z, r54.x, r54.w
 52[46f000d1_2010100a] shr.b r52.y, c2.z, 16
 53[465000da_100a00c9] mull.u r54.z, r50.y, c2.z
 54[465000d4_00d100c9] mull.u r53.x, r50.y, r52.y
 55[46d000d7_201000d4] shl.b r53.w, r53.x, 16
 56[421000dd_00da00d7] add.u r55.y, r53.w, r54.z
 57[46f000c3_201000c9] shr.b r48.w, r50.y, 16
 58[465000cd_00c3100a] mull.u r51.y, c2.z, r48.w
 59[46d000d0_201000cd] shl.b r52.x, r51.y, 16
 60[421000d3_00dd00d0] add.u r52.w, r52.x, r55.y
 61[421000d6_00cb00d3] add.u r53.z, r52.w, r50.w
 62[46d000d9_200300d6] shl.b r54.y, r53.z, 3
 63[46f000c4_201000ca] shr.b r49.x, r50.z, 16
 64[465000ce_00c4100a] mull.u r51.z, c2.z, r49.x
 65[46d000d1_201000ce] shl.b r52.y, r51.z, 16
 66[421000d4_00de00d1] add.u r53.x, r52.y, r55.z
 67[421000d7_00cb00d4] add.u r53.w, r53.x, r50.w
 68[46500009_100a0000] mull.u r2.y, r0.x, c2.z
 69[202cc00a_00000002] mov.u32u32 r2.z, c0.z
 70[61818009_00090000] madsh.m16 r2.y, r0.x, r0.w, r2.y
 71[202cc00b_00000003] mov.u32u32 r2.w, c0.w
 72[61800009_0009100a] madsh.m16 r2.y, c2.z, r0.x, r2.y
 73[202cc011_00000006] mov.u32u32 r4.y, c1.z
 74[202cc012_00000007] mov.u32u32 r4.z, c1.w
 75[200cd017_000000cf] (ss)mov.u32u32 r5.w, r51.w
 76[46d000cf_200300cf] shl.b r51.w, r51.w, 3
 77[42100009_00cb0009] add.u r2.y, r2.y, r50.w
 78[202cc013_00000004] mov.u32u32 r4.w, c1.x
 79[202cc014_00000005] mov.u32u32 r5.x, c1.y
 80[202cc015_00000000] mov.u32u32 r5.y, c0.x
 81[202cc016_00000001] mov.u32u32 r5.z, c0.y
 82[204cc00c_0f0f0f0f] mov.u32u32 r3.x, 0xf0f0f0f
 83[42101018_200400cf] (ss)add.u r6.x, r51.w, 4
 84[c006000d_04c2a013] ldg.a.u32 r3.y, g[r2.z+(r2.y<<4)], 4
 85[c0060019_04c4702f] ldg.a.u32 r6.y, g[r4.y+(r5.w<<5)], 4
 86[46d000cf_201000cc] shl.b r51.w, r51.x, 16
 87[421000d2_00dc00cf] add.u r52.z, r51.w, r55.x
 88[421000d5_00cb00d2] add.u r53.y, r52.z, r50.w
 89[46d000d8_200300d5] shl.b r54.x, r53.y, 3
 90[421000cb_200100cb] add.u r50.w, r50.w, 1
 91[300cc001_0000001c] (sy)mov.u32u32 r0.y, r7.x
 92[43900002_1020000d] and.b r0.z, r3.y, c8.x
 93[4390000a_1020000e] and.b r2.z, r3.z, c8.x
 94[6406850d_000cb004] (rpt1)shrm r3.y, 4, (r)r3.y, r3.x
 95[6681000b_00046019] dp2acc.mixed.low r2.w, r6.y, r0.z, r1.x
 96[c006001c_04c44031] ldg.a.u32 r7.x, g[r4.y+(r6.x<<2)], 4
 97[00001000_00000000] (ss)nop
 98[c0060017_02c4d02f] ldg.a.u32 r5.w, g[r4.w+(r5.w<<3)], 2
 99[00000100_00000000] (rpt1)nop
100[66810019_400b6019] dp2acc.mixed.high r6.y, r6.y, r0.z, r2.w
101[4390000b_1020000f] and.b r2.w, r3.w, c8.x
102[6407840f_000c3004] shrm r3.w, 4, r3.w, r3.x
103[6408040c_000c3004] shrm r3.x, 4, r4.x, r3.x
104[66850019_0019601a] dp2acc.mixed.low r6.y, r6.z, r2.z, r6.y
105[43980010_10200010] (nop2) and.b r4.x, r4.x, c8.x
106[6685001a_4019601a] dp2acc.mixed.high r6.z, r6.z, r2.z, r6.y
107[c0060019_01c54013] ldg.a.u32 r6.y, g[r5.y+(r2.y<<2)], 1
108[00000200_00000000] (rpt2)nop
109[6685881a_001ae01b] (nop3) dp2acc.mixed.low r6.z, r6.w, r2.w, r6.z
110[6685801b_401a601b] dp2acc.mixed.high r6.w, r6.w, r2.w, r6.z
111[200cc01a_000000d5] mov.u32u32 r6.z, r53.y
112[00000100_00000000] (rpt1)nop
113[6688081b_001be001] (nop3) dp2acc.mixed.low r6.w, r0.y, r4.x, r6.w
114[66880001_401b6001] dp2acc.mixed.high r0.y, r0.y, r4.x, r6.w
115[200cc01b_000000d6] mov.u32u32 r6.w, r53.z
116[00000100_00000000] (rpt1)nop
117[76868001_0001601c] (sy)dp2acc.mixed.low r0.y, r7.x, r3.y, r0.y
118[200cc0df_00000018] mov.u32u32 r55.w, r6.x
119[40700817_00170019] (nop1) mul.f r5.w, r6.y, r5.w
120[6686881c_4001e01c] (nop3) dp2acc.mixed.high r7.x, r7.x, r3.y, r0.y
121[6687081c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r3.z, r7.x
122[6687001d_401c601d] dp2acc.mixed.high r7.y, r7.y, r3.z, r7.x
123[200cc01c_000000d7] mov.u32u32 r7.x, r53.w
124[46d800d7_200300d7] (nop2) shl.b r53.w, r53.w, 3
125[6687881d_001de01e] (nop3) dp2acc.mixed.low r7.y, r7.z, r3.w, r7.y
126[6687801e_401d601e] dp2acc.mixed.high r7.z, r7.z, r3.w, r7.y
127[4218001d_200400d8] (nop2) add.u r7.y, r54.x, 4
128[6686001e_001e601f] dp2acc.mixed.low r7.z, r7.w, r3.x, r7.z
129[46d818df_200300df] (ss)(nop3) shl.b r55.w, r55.w, 3
130[6686001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r3.x, r7.z
131[4218001e_200400d9] (nop2) add.u r7.z, r54.y, 4
132[4258181f_00df001f] (ss)(nop3) sub.u r7.w, r7.w, r55.w
133[2014401f_0000001f] cov.s32f32 r7.w, r7.w
134[00000200_00000000] (rpt2)nop
135[638b8008_0008001f] mad.f32 r2.x, r7.w, r5.w, r2.x
136[c0060015_04c47035] ldg.a.u32 r5.y, g[r4.y+(r6.z<<5)], 4
137[4210001f_200400d7] add.u r7.w, r53.w, 4
138[76810801_0004e015] (sy)(nop3) dp2acc.mixed.low r0.y, r5.y, r0.z, r1.x
139[66810815_4001e015] (nop3) dp2acc.mixed.high r5.y, r5.y, r0.z, r0.y
140[66850815_0015e016] (nop3) dp2acc.mixed.low r5.y, r5.z, r2.z, r5.y
141[66850816_4015e016] (nop3) dp2acc.mixed.high r5.z, r5.z, r2.z, r5.y
142[66858816_0016e017] (nop3) dp2acc.mixed.low r5.z, r5.w, r2.w, r5.z
143[66858817_4016e017] (nop3) dp2acc.mixed.high r5.w, r5.w, r2.w, r5.z
144[66880817_0017e018] (nop3) dp2acc.mixed.low r5.w, r6.x, r4.x, r5.w
145[66880818_4017e018] (nop3) dp2acc.mixed.high r6.x, r6.x, r4.x, r5.w
146[200cc001_00000018] mov.u32u32 r0.y, r6.x
147[c0060015_04c4403b] ldg.a.u32 r5.y, g[r4.y+(r7.y<<2)], 4
148[300cc020_00000015] (sy)mov.u32u32 r8.x, r5.y
149[00000200_00000000] (rpt2)nop
150[66868001_00016020] dp2acc.mixed.low r0.y, r8.x, r3.y, r0.y
151[200cc020_00000015] mov.u32u32 r8.x, r5.y
152[00000200_00000000] (rpt2)nop
153[66868815_4001e020] (nop3) dp2acc.mixed.high r5.y, r8.x, r3.y, r0.y
154[66870815_0015e016] (nop3) dp2acc.mixed.low r5.y, r5.z, r3.z, r5.y
155[66870816_4015e016] (nop3) dp2acc.mixed.high r5.z, r5.z, r3.z, r5.y
156[66878816_0016e017] (nop3) dp2acc.mixed.low r5.z, r5.w, r3.w, r5.z
157[66878017_40166017] dp2acc.mixed.high r5.w, r5.w, r3.w, r5.z
158[c0060015_02c4d035] ldg.a.u32 r5.y, g[r4.w+(r6.z<<3)], 2
159[00000200_00000000] (rpt2)nop
160[66860817_0017e018] (nop3) dp2acc.mixed.low r5.w, r6.x, r3.x, r5.w
161[66860818_4017e018] (nop3) dp2acc.mixed.high r6.x, r6.x, r3.x, r5.w
162[200cc009_00000018] mov.u32u32 r2.y, r6.x
163[300cc0da_00000016] (sy)mov.u32u32 r54.z, r5.z
164[40780815_00150019] (nop3) mul.f r5.y, r6.y, r5.y
165[200cc001_00000015] mov.u32u32 r0.y, r5.y
166[46d010da_200300da] (ss)shl.b r54.z, r54.z, 3
167[c0060015_04c47037] ldg.a.u32 r5.y, g[r4.y+(r6.w<<5)], 4
168[42581809_00da0009] (ss)(nop3) sub.u r2.y, r2.y, r54.z
169[20144009_00000009] cov.s32f32 r2.y, r2.y
170[00000200_00000000] (rpt2)nop
171[63808007_00070009] mad.f32 r1.w, r2.y, r0.y, r1.w
172[200cc009_0000001c] mov.u32u32 r2.y, r7.x
173[200cc001_0000001b] mov.u32u32 r0.y, r6.w
174[c006001a_04c4403d] ldg.a.u32 r6.z, g[r4.y+(r7.z<<2)], 4
175[7681081e_0004e015] (sy)(nop3) dp2acc.mixed.low r7.z, r5.y, r0.z, r1.x
176[66810815_401ee015] (nop3) dp2acc.mixed.high r5.y, r5.y, r0.z, r7.z
177[66850815_0015e016] (nop3) dp2acc.mixed.low r5.y, r5.z, r2.z, r5.y
178[66850816_4015e016] (nop3) dp2acc.mixed.high r5.z, r5.z, r2.z, r5.y
179[66858816_0016e017] (nop3) dp2acc.mixed.low r5.z, r5.w, r2.w, r5.z
180[66858017_40166017] dp2acc.mixed.high r5.w, r5.w, r2.w, r5.z
181[c0060015_02c4d003] ldg.a.u32 r5.y, g[r4.w+(r0.y<<3)], 2
182[00000200_00000000] (rpt2)nop
183[66880817_0017e018] (nop3) dp2acc.mixed.low r5.w, r6.x, r4.x, r5.w
184[66880818_4017e018] (nop3) dp2acc.mixed.high r6.x, r6.x, r4.x, r5.w
185[66868818_0018e01a] (nop3) dp2acc.mixed.low r6.x, r6.z, r3.y, r6.x
186[6686881a_4018e01a] (nop3) dp2acc.mixed.high r6.z, r6.z, r3.y, r6.x
187[6687081a_001ae01b] (nop3) dp2acc.mixed.low r6.z, r6.w, r3.z, r6.z
188[6687081b_401ae01b] (nop3) dp2acc.mixed.high r6.w, r6.w, r3.z, r6.z
189[6687881b_001be01c] (nop3) dp2acc.mixed.low r6.w, r7.x, r3.w, r6.w
190[6687881c_401be01c] (nop3) dp2acc.mixed.high r7.x, r7.x, r3.w, r6.w
191[6686081c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r3.x, r7.x
192[6686001d_401c601d] dp2acc.mixed.high r7.y, r7.y, r3.x, r7.x
193[300cc0db_00000016] (sy)mov.u32u32 r54.w, r5.z
194[40780815_00150019] (nop3) mul.f r5.y, r6.y, r5.y
195[200cc001_00000015] mov.u32u32 r0.y, r5.y
196[00001000_00000000] (ss)nop
197[c0060015_04c47013] ldg.a.u32 r5.y, g[r4.y+(r2.y<<5)], 4
198[46d000db_200300db] shl.b r54.w, r54.w, 3
199[4258181d_00db001d] (ss)(nop3) sub.u r7.y, r7.y, r54.w
200[2014401d_0000001d] cov.s32f32 r7.y, r7.y
201[00000200_00000000] (rpt2)nop
202[63808006_0006001d] mad.f32 r1.z, r7.y, r0.y, r1.z
203[c006001a_04c4403f] ldg.a.u32 r6.z, g[r4.y+(r7.w<<2)], 4
204[00001000_00000000] (ss)nop
205[c006001e_02c4d013] ldg.a.u32 r7.z, g[r4.w+(r2.y<<3)], 2
206[76810001_00046015] (sy)dp2acc.mixed.low r0.y, r5.y, r0.z, r1.x
207[200cc0dc_0000001f] mov.u32u32 r55.x, r7.w
208[40700819_001e0019] (nop1) mul.f r6.y, r6.y, r7.z
209[66810815_4001e015] (nop3) dp2acc.mixed.high r5.y, r5.y, r0.z, r0.y
210[66850815_0015e016] (nop3) dp2acc.mixed.low r5.y, r5.z, r2.z, r5.y
211[66850016_40156016] dp2acc.mixed.high r5.z, r5.z, r2.z, r5.y
212[46d818dc_200300dc] (ss)(nop3) shl.b r55.x, r55.x, 3
213[66858816_0016e017] (nop3) dp2acc.mixed.low r5.z, r5.w, r2.w, r5.z
214[66858817_4016e017] (nop3) dp2acc.mixed.high r5.w, r5.w, r2.w, r5.z
215[66880817_0017e018] (nop3) dp2acc.mixed.low r5.w, r6.x, r4.x, r5.w
216[66880818_4017e018] (nop3) dp2acc.mixed.high r6.x, r6.x, r4.x, r5.w
217[66868818_0018e01a] (nop3) dp2acc.mixed.low r6.x, r6.z, r3.y, r6.x
218[6686881a_4018e01a] (nop3) dp2acc.mixed.high r6.z, r6.z, r3.y, r6.x
219[6687081a_001ae01b] (nop3) dp2acc.mixed.low r6.z, r6.w, r3.z, r6.z
220[6687081b_401ae01b] (nop3) dp2acc.mixed.high r6.w, r6.w, r3.z, r6.z
221[6687881b_001be01c] (nop3) dp2acc.mixed.low r6.w, r7.x, r3.w, r6.w
222[6687881c_401be01c] (nop3) dp2acc.mixed.high r7.x, r7.x, r3.w, r6.w
223[6686081c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r3.x, r7.x
224[6686081d_401ce01d] (nop3) dp2acc.mixed.high r7.y, r7.y, r3.x, r7.x
225[4258181d_00dc001d] (ss)(nop3) sub.u r7.y, r7.y, r55.x
226[2014401d_0000001d] cov.s32f32 r7.y, r7.y
227[00000200_00000000] (rpt2)nop
228[638c8005_0005001d] mad.f32 r1.y, r7.y, r6.y, r1.y
229[01000000_ffffff35] jump #l26
230[46f000dd_2010100e] l230:
230[46f000dd_2010100e] shr.b r55.y, c3.z, 16
231[465000de_100e00c1] mull.u r55.z, r48.y, c3.z
232[465000dd_00dd00c1] mull.u r55.y, r48.y, r55.y
233[46d000dd_201000dd] shl.b r55.y, r55.y, 16
234[46f000c1_201000c1] shr.b r48.y, r48.y, 16
235[421000dd_00de00dd] add.u r55.y, r55.y, r55.z
236[465000c1_00c1100e] mull.u r48.y, c3.z, r48.y
237[46d000c1_201000c1] shl.b r48.y, r48.y, 16
238[421000c1_00dd00c1] add.u r48.y, r48.y, r55.y
239[429049c0_100d00c5] (rpt1)cmps.u.lt hr48.x, (r)r49.y, c3.y
240[202cc002_00000008] mov.u32u32 r0.z, c2.x
241[202cc003_00000009] mov.u32u32 r0.w, c2.y
242[42101004_000000c1] (ss)add.u r1.x, r48.y, r0.x
243[429040c2_100d00c7] cmps.u.lt hr48.z, r49.w, c3.y
244[42ad08f8_200000c0] (nop3) cmps.s.ne p0.x, hr48.x, h(0)
245[00000100_00000000] (rpt1)nop
246[c0d60504_01800010] stg.a.u32 g[r0.z+(r1.x<<2)], r2.x, 1
247[00000000_00000000] nop
248[00900000_0000000f] br !p0.x, #l263
249[46f000c2_2010100e] shr.b r48.z, c3.z, 16
250[465000c3_100e00c5] mull.u r48.w, r49.y, c3.z
251[465000c2_00c200c5] mull.u r48.z, r49.y, r48.z
252[46d000c2_201000c2] shl.b r48.z, r48.z, 16
253[46f000c5_201000c5] shr.b r49.y, r49.y, 16
254[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
255[465000c5_00c5100e] mull.u r49.y, c3.z, r49.y
256[46d000c5_201000c5] shl.b r49.y, r49.y, 16
257[421000c5_00c200c5] add.u r49.y, r49.y, r48.z
258[202cc009_00000009] mov.u32u32 r2.y, c2.y
259[202cd008_00000008] (ss)mov.u32u32 r2.x, c2.x
260[4218080a_000000c5] (nop3) add.u r2.z, r49.y, r0.x
261[00000200_00000000] (rpt2)nop
262[c0d6110a_0180000e] stg.a.u32 g[r2.x+(r2.z<<2)], r1.w, 1
263[42ad08f8_200000c1] l263:
263[42ad08f8_200000c1] (nop3) cmps.s.ne p0.x, hr48.y, h(0)
264[00000200_00000000] (rpt2)nop
265[00900000_0000000f] br !p0.x, #l280
266[46f000c4_2010100e] shr.b r49.x, c3.z, 16
267[465000c5_100e00c6] mull.u r49.y, r49.z, c3.z
268[465000c4_00c400c6] mull.u r49.x, r49.z, r49.x
269[46d000c4_201000c4] shl.b r49.x, r49.x, 16
270[46f000c6_201000c6] shr.b r49.z, r49.z, 16
271[421000c4_00c500c4] add.u r49.x, r49.x, r49.y
272[465000c6_00c6100e] mull.u r49.z, c3.z, r49.z
273[46d000c6_201000c6] shl.b r49.z, r49.z, 16
274[421000c6_00c400c6] add.u r49.z, r49.z, r49.x
275[202cc00b_00000008] mov.u32u32 r2.w, c2.x
276[202cc00c_00000009] mov.u32u32 r3.x, c2.y
277[4218180d_000000c6] (ss)(nop3) add.u r3.y, r49.z, r0.x
278[00000200_00000000] (rpt2)nop
279[c0d6170d_0180000c] stg.a.u32 g[r2.w+(r3.y<<2)], r1.z, 1
280[42ad18f8_200000c2] l280:
280[42ad18f8_200000c2] (ss)(nop3) cmps.s.ne p0.x, hr48.z, h(0)
281[00000200_00000000] (rpt2)nop
282[00900000_0000000f] br !p0.x, #l297
283[46f000c6_2010100e] shr.b r49.z, c3.z, 16
284[465000c8_100e00c7] mull.u r50.x, r49.w, c3.z
285[465000c6_00c600c7] mull.u r49.z, r49.w, r49.z
286[46d000c6_201000c6] shl.b r49.z, r49.z, 16
287[46f000c7_201000c7] shr.b r49.w, r49.w, 16
288[421000c6_00c800c6] add.u r49.z, r49.z, r50.x
289[465000c7_00c7100e] mull.u r49.w, c3.z, r49.w
290[46d000c7_201000c7] shl.b r49.w, r49.w, 16
291[421000c7_00c600c7] add.u r49.w, r49.w, r49.z
292[202cc00e_00000008] mov.u32u32 r3.z, c2.x
293[202cc00f_00000009] mov.u32u32 r3.w, c2.y
294[42181800_000000c7] (ss)(nop3) add.u r0.x, r49.w, r0.x
295[00000200_00000000] (rpt2)nop
296[c0d61d00_0180000a] stg.a.u32 g[r3.z+(r0.x<<2)], r1.y, 1
297[0b000000_00000000] l297:
297[0b000000_00000000] (jp)end
298[00000000_00000000] nop
299[00000000_00000000] nop
300[00000000_00000000] nop
301[00000000_00000000] nop
302[00000000_00000000] nop
303[00000000_00000000] nop
