  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[46f000c3_20011009] shr.b r48.w, c2.y, 1
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[20244003_00000008] mov.f32f32 r0.w, c2.x
  8[204cc004_00000000] mov.u32u32 r1.x, 0
  9[42181800_000000c0] (ss)(nop3) add.u r0.x, r48.x, r0.x
 10[46d80805_20010000] (nop3) shl.b r1.y, r0.x, 1
 11[429808f9_100a0005] (nop3) cmps.u.lt p0.y, r1.y, c2.z
 12[00000200_00000000] (rpt2)nop
 13[00b00000_00000259] br !p0.y, #l614
 14[204cc0c4_00000000] mov.u32u32 r49.x, 0
 15[42100000_00001010] add.u r0.x, c4.x, r0.x
 16[204cc006_00000000] mov.u32u32 r1.z, 0
 17[204cc007_00000000] mov.u32u32 r1.w, 0
 18[429340ca_100800c4] l18:
 18[429340ca_100800c4] cmps.u.ge hr50.z, r49.x, c2.x
 19[42ad18f9_200000ca] (ss)(nop3) cmps.s.ne p0.y, hr50.z, h(0)
 20[00000200_00000000] (rpt2)nop
 21[00a00000_00000245] br p0.y, #l602
 22[46f000c6_201000c4] shr.b r49.z, r49.x, 16
 23[465000c7_204900c4] mull.u r49.w, r49.x, 73
 24[465000c6_00c62049] mull.u r49.z, 73, r49.z
 25[46d000c6_201000c6] shl.b r49.z, r49.z, 16
 26[421000c6_00c700c6] add.u r49.z, r49.z, r49.w
 27[46500008_10080000] mull.u r2.x, r0.x, c2.x
 28[202cc009_00000004] mov.u32u32 r2.y, c1.x
 29[61818008_00080000] madsh.m16 r2.x, r0.x, r0.w, r2.x
 30[202cc00a_00000005] mov.u32u32 r2.z, c1.y
 31[61800008_00081008] madsh.m16 r2.x, c2.x, r0.x, r2.x
 32[202cc00b_00000000] mov.u32u32 r2.w, c0.x
 33[42101015_204100c6] (ss)add.u r5.y, r49.z, 65
 34[42100016_204500c6] add.u r5.z, r49.z, 69
 35[42100008_00c40008] add.u r2.x, r2.x, r49.x
 36[421000c4_200100c4] add.u r49.x, r49.x, 1
 37[202cc00c_00000001] mov.u32u32 r3.x, c0.y
 38[202cc00d_00000002] mov.u32u32 r3.y, c0.z
 39[202cc00e_00000003] mov.u32u32 r3.z, c0.w
 40[200cc017_000000c6] mov.u32u32 r5.w, r49.z
 41[c006001c_04c2402b] ldg.a.u32 r7.x, g[r2.y+(r5.y<<2)], 4
 42[46d0000f_20050008] shl.b r3.w, r2.x, 5
 43[c006002f_04c2402d] ldg.a.u32 r11.w, g[r2.y+(r5.z<<2)], 4
 44[42100018_200100c6] add.u r6.x, r49.z, 1
 45[204cc010_03030303] mov.u32u32 r4.x, 0x3030303
 46[42100019_200500c6] add.u r6.y, r49.z, 5
 47[42100011_2004000f] add.u r4.y, r3.w, 4
 48[4210001a_00c62009] add.u r6.z, 9, r49.z
 49[c0060033_01c2402f] ldg.a.u32 r12.w, g[r2.y+(r5.w<<2)], 1
 50[c0060034_02c2d011] ldg.a.u32 r13.x, g[r2.w+(r2.x<<3)], 2
 51[4210001b_00c6200d] add.u r6.w, 13, r49.z
 52[c0060036_04c3401f] ldg.a.u32 r13.z, g[r3.y+(r3.w<<2)], 4
 53[42100012_2008000f] add.u r4.z, r3.w, 8
 54[42100013_200c000f] add.u r4.w, r3.w, 12
 55[42100014_2010000f] add.u r5.x, r3.w, 16
 56[42100024_2014000f] add.u r9.x, r3.w, 20
 57[c006003a_04c34023] ldg.a.u32 r14.z, g[r3.y+(r4.y<<2)], 4
 58[00001000_00000000] (ss)nop
 59[c0060015_04c24031] ldg.a.u32 r5.y, g[r2.y+(r6.x<<2)], 4
 60[42100029_2018000f] add.u r10.y, r3.w, 24
 61[4210002a_201c000f] add.u r10.z, r3.w, 28
 62[42100020_00c62011] add.u r8.x, 17, r49.z
 63[42100021_00c62015] add.u r8.y, 21, r49.z
 64[42100022_00c62019] add.u r8.z, 25, r49.z
 65[42100023_00c6201d] add.u r8.w, 29, r49.z
 66[42100025_00c62021] add.u r9.y, 33, r49.z
 67[42100026_00c62025] add.u r9.z, 37, r49.z
 68[42100027_00c62029] add.u r9.w, 41, r49.z
 69[42100028_00c6202d] add.u r10.x, 45, r49.z
 70[4210002b_00c62031] add.u r10.w, 49, r49.z
 71[4210002c_00c62035] add.u r11.x, 53, r49.z
 72[4210002d_00c62039] add.u r11.y, 57, r49.z
 73[4210002e_00c6203d] add.u r11.z, 61, r49.z
 74[300cc0c8_0000001c] (sy)mov.u32u32 r50.x, r7.x
 75[200cc0ce_00000031] mov.u32u32 r51.z, r12.y
 76[200cc0cc_0000002f] mov.u32u32 r51.x, r11.w
 77[200cc0c9_0000001d] mov.u32u32 r50.y, r7.y
 78[200cc0ca_0000001e] mov.u32u32 r50.z, r7.z
 79[200cc0cb_0000001f] mov.u32u32 r50.w, r7.w
 80[200cc0cd_00000030] mov.u32u32 r51.y, r12.x
 81[200cc0cf_00000032] mov.u32u32 r51.w, r12.z
 82[200cc001_00000018] mov.u32u32 r0.y, r6.x
 83[4390003e_1020003b] and.b r15.z, r14.w, c8.x
 84[40700934_00330034] (rpt1)mul.f r13.x, (r)r13.x, r12.w
 85[641d843f_00103002] shrm r15.w, 2, r14.w, r4.x
 86[641b8433_00103002] shrm r12.w, 2, r13.w, r4.x
 87[46d010d0_201000c8] (ss)shl.b r52.x, r50.x, 16
 88[471000d4_201000c8] ashr.b r53.x, r50.x, 16
 89[46d000de_201000ce] shl.b r55.z, r51.z, 16
 90[471000c2_201000ce] ashr.b r48.z, r51.z, 16
 91[46d000dc_201000cc] shl.b r55.x, r51.x, 16
 92[471000c0_201000cc] ashr.b r48.x, r51.x, 16
 93[46d000d1_201000c9] shl.b r52.y, r50.y, 16
 94[471000d5_201000c9] ashr.b r53.y, r50.y, 16
 95[46d000d2_201000ca] shl.b r52.z, r50.z, 16
 96[471000d6_201000ca] ashr.b r53.z, r50.z, 16
 97[46d000d3_201000cb] shl.b r52.w, r50.w, 16
 98[471000d7_201000cb] ashr.b r53.w, r50.w, 16
 99[46d000dd_201000cd] shl.b r55.y, r51.y, 16
100[471000c1_201000cd] ashr.b r48.y, r51.y, 16
101[46d000df_201000cf] shl.b r55.w, r51.w, 16
102[471000c3_201000cf] ashr.b r48.w, r51.w, 16
103[471000d8_201000d0] ashr.b r54.x, r52.x, 16
104[471000c7_201000de] ashr.b r49.w, r55.z, 16
105[471000c5_201000dc] ashr.b r49.y, r55.x, 16
106[47100ad9_201000d1] (rpt2)ashr.b r54.y, (r)r52.y, 16
107[471000c6_201000dd] ashr.b r49.z, r55.y, 16
108[471000c8_201000df] ashr.b r50.x, r55.w, 16
109[421000d8_00d400d8] add.u r54.x, r54.x, r53.x
110[421000d8_00d900d8] add.u r54.x, r54.x, r54.y
111[421000d8_00d500d8] add.u r54.x, r54.x, r53.y
112[421000d8_00da00d8] add.u r54.x, r54.x, r54.z
113[421000d8_00d600d8] add.u r54.x, r54.x, r53.z
114[421000d8_00db00d8] add.u r54.x, r54.x, r54.w
115[421000d8_00d700d8] add.u r54.x, r54.x, r53.w
116[421000d8_00c500d8] add.u r54.x, r54.x, r49.y
117[421000d8_00c000d8] add.u r54.x, r54.x, r48.x
118[421000d8_00c600d8] add.u r54.x, r54.x, r49.z
119[421000d8_00c100d8] add.u r54.x, r54.x, r48.y
120[421000d8_00c700d8] add.u r54.x, r54.x, r49.w
121[421000d8_00c200d8] add.u r54.x, r54.x, r48.z
122[421000d8_00c800d8] add.u r54.x, r54.x, r50.x
123[421000d8_00c300d8] add.u r54.x, r54.x, r48.w
124[4390001c_10200036] and.b r7.x, r13.z, c8.x
125[641b042f_00103002] shrm r11.w, 2, r13.z, r4.x
126[641b0430_00103004] shrm r12.x, 4, r13.z, r4.x
127[641b0436_00103006] shrm r13.z, 6, r13.z, r4.x
128[668e0031_00046015] dp2acc.mixed.low r12.y, r5.y, r7.x, r1.x
129[4390000b_1020003c] and.b r2.w, r15.x, c8.x
130[641c0402_00103002] shrm r0.z, 2, r14.x, r4.x
131[641e040c_00103002] shrm r3.x, 2, r15.x, r4.x
132[668e001c_40316015] dp2acc.mixed.high r7.x, r5.y, r7.x, r12.y
133[641c0408_00103004] shrm r2.x, 4, r14.x, r4.x
134[641e040f_00103004] shrm r3.w, 4, r15.x, r4.x
135[641e043c_00103006] shrm r15.x, 6, r15.x, r4.x
136[6697801c_001c6016] dp2acc.mixed.low r7.x, r5.z, r11.w, r7.x
137[43900032_10200039] and.b r12.z, r14.y, c8.x
138[641c8c11_00103002] (nop1) shrm r4.y, 2, r14.y, r4.x
139[6697802f_401c6016] dp2acc.mixed.high r11.w, r5.z, r11.w, r7.x
140[4398001c_1020003a] (nop2) and.b r7.x, r14.z, c8.x
141[6698002f_002f6017] dp2acc.mixed.low r11.w, r5.w, r12.x, r11.w
142[668e0031_0004e015] (nop2) dp2acc.mixed.low r12.y, r5.y, r7.x, r1.x
143[66980030_402f6017] dp2acc.mixed.high r12.x, r5.w, r12.x, r11.w
144[668e0015_40316015] dp2acc.mixed.high r5.y, r5.y, r7.x, r12.y
145[c006001c_04c24033] ldg.a.u32 r7.x, g[r2.y+(r6.y<<2)], 4
146[641d042f_00103002] shrm r11.w, 2, r14.z, r4.x
147[43900031_10200038] and.b r12.y, r14.x, c8.x
148[669b0030_00306001] dp2acc.mixed.low r12.x, r0.y, r13.z, r12.x
149[200cc001_00000018] mov.u32u32 r0.y, r6.x
150[66978015_00156016] dp2acc.mixed.low r5.y, r5.z, r11.w, r5.y
151[641e9419_00103004] (ss)shrm r6.y, 4, r15.y, r4.x
152[641c0438_00103006] shrm r14.x, 6, r14.x, r4.x
153[669b0036_40306001] dp2acc.mixed.high r13.z, r0.y, r13.z, r12.x
154[66978016_40156016] dp2acc.mixed.high r5.z, r5.z, r11.w, r5.y
155[641d0430_00103004] shrm r12.x, 4, r14.z, r4.x
156[641d043a_00103006] shrm r14.z, 6, r14.z, r4.x
157[641d8401_00103004] shrm r0.y, 4, r14.w, r4.x
158[641d843b_00103006] shrm r14.w, 6, r14.w, r4.x
159[66980016_00166017] dp2acc.mixed.low r5.z, r5.w, r12.x, r5.z
160[641c8415_00103004] shrm r5.y, 4, r14.y, r4.x
161[641c8c39_00103006] (nop1) shrm r14.y, 6, r14.y, r4.x
162[66980017_40166017] dp2acc.mixed.high r5.w, r5.w, r12.x, r5.z
163[43900030_10200037] and.b r12.x, r13.w, c8.x
164[43900816_1020003d] (nop1) and.b r5.z, r15.y, c8.x
165[669d0817_0017e018] (nop3) dp2acc.mixed.low r5.w, r6.x, r14.z, r5.w
166[669d0018_40176018] dp2acc.mixed.high r6.x, r6.x, r14.z, r5.w
167[641b843a_00103004] shrm r14.z, 4, r13.w, r4.x
168[641b8437_00103006] shrm r13.w, 6, r13.w, r4.x
169[641e8417_00103002] shrm r5.w, 2, r15.y, r4.x
170[641e843d_00103006] shrm r15.y, 6, r15.y, r4.x
171[300cc02f_0000001c] (sy)mov.u32u32 r11.w, r7.x
172[00000200_00000000] (rpt2)nop
173[66980036_0036602f] dp2acc.mixed.low r13.z, r11.w, r12.x, r13.z
174[200cc02f_0000001c] mov.u32u32 r11.w, r7.x
175[00000200_00000000] (rpt2)nop
176[66980030_4036602f] dp2acc.mixed.high r12.x, r11.w, r12.x, r13.z
177[200cc02f_0000001c] mov.u32u32 r11.w, r7.x
178[00000100_00000000] (rpt1)nop
179[66998030_0030601d] dp2acc.mixed.low r12.x, r7.y, r12.w, r12.x
180[669f0018_0018602f] dp2acc.mixed.low r6.x, r11.w, r15.z, r6.x
181[200cc02f_0000001c] mov.u32u32 r11.w, r7.x
182[00000000_00000000] nop
183[66998833_4030601d] (nop1) dp2acc.mixed.high r12.w, r7.y, r12.w, r12.x
184[669f081c_4018602f] (nop1) dp2acc.mixed.high r7.x, r11.w, r15.z, r6.x
185[669d0833_0033601e] (nop1) dp2acc.mixed.low r12.w, r7.z, r14.z, r12.w
186[669f881c_001c601d] (nop1) dp2acc.mixed.low r7.x, r7.y, r15.w, r7.x
187[669d083a_4033601e] (nop1) dp2acc.mixed.high r14.z, r7.z, r14.z, r12.w
188[669f881d_401c601d] (nop1) dp2acc.mixed.high r7.y, r7.y, r15.w, r7.x
189[669b883a_003a601f] (nop1) dp2acc.mixed.low r14.z, r7.w, r13.w, r14.z
190[6680881d_001d601e] (nop1) dp2acc.mixed.low r7.y, r7.z, r0.y, r7.y
191[669b8837_403a601f] (nop1) dp2acc.mixed.high r13.w, r7.w, r13.w, r14.z
192[6680801e_401d601e] dp2acc.mixed.high r7.z, r7.z, r0.y, r7.y
193[200cc001_0000001b] mov.u32u32 r0.y, r6.w
194[c006001a_04c24035] ldg.a.u32 r6.z, g[r2.y+(r6.z<<2)], 4
195[00000100_00000000] (rpt1)nop
196[669d881e_001ee01f] (nop3) dp2acc.mixed.low r7.z, r7.w, r14.w, r7.z
197[669d801f_401e601f] dp2acc.mixed.high r7.w, r7.w, r14.w, r7.z
198[76988037_0037e01a] (sy)(nop2) dp2acc.mixed.low r13.w, r6.z, r12.y, r13.w
199[6685801f_001f601a] dp2acc.mixed.low r7.w, r6.z, r2.w, r7.w
200[66988031_4037e01a] (nop2) dp2acc.mixed.high r12.y, r6.z, r12.y, r13.w
201[6685801a_401f601a] dp2acc.mixed.high r6.z, r6.z, r2.w, r7.w
202[66810031_0031601b] dp2acc.mixed.low r12.y, r6.w, r0.z, r12.y
203[200cc00b_0000001c] mov.u32u32 r2.w, r7.x
204[00000000_00000000] nop
205[6686001a_001a601b] dp2acc.mixed.low r6.z, r6.w, r3.x, r6.z
206[66810002_4031e01b] (nop2) dp2acc.mixed.high r0.z, r6.w, r0.z, r12.y
207[6686001b_401a601b] dp2acc.mixed.high r6.w, r6.w, r3.x, r6.z
208[66840002_0002600b] dp2acc.mixed.low r0.z, r2.w, r2.x, r0.z
209[200cc00b_0000001c] mov.u32u32 r2.w, r7.x
210[00000000_00000000] nop
211[6687881b_001b601c] (nop1) dp2acc.mixed.low r6.w, r7.x, r3.w, r6.w
212[66840008_4002600b] dp2acc.mixed.high r2.x, r2.w, r2.x, r0.z
213[200cc002_00000019] mov.u32u32 r0.z, r6.y
214[6687801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r3.w, r6.w
215[c0060018_04c24003] ldg.a.u32 r6.x, g[r2.y+(r0.y<<2)], 4
216[00000000_00000000] nop
217[669c0808_0008601d] (nop1) dp2acc.mixed.low r2.x, r7.y, r14.x, r2.x
218[669e081c_001c601d] (nop1) dp2acc.mixed.low r7.x, r7.y, r15.x, r7.x
219[669c0838_4008601d] (nop1) dp2acc.mixed.high r14.x, r7.y, r14.x, r2.x
220[669e001d_401c601d] dp2acc.mixed.high r7.y, r7.y, r15.x, r7.x
221[300cc001_00000018] (sy)mov.u32u32 r0.y, r6.x
222[00000100_00000000] (rpt1)nop
223[668b001d_001d6018] dp2acc.mixed.low r7.y, r6.x, r5.z, r7.y
224[66990038_00386001] dp2acc.mixed.low r14.x, r0.y, r12.z, r14.x
225[200cc001_00000018] mov.u32u32 r0.y, r6.x
226[00000000_00000000] nop
227[668b0018_401d6018] dp2acc.mixed.high r6.x, r6.x, r5.z, r7.y
228[c006001c_04c34025] ldg.a.u32 r7.x, g[r3.y+(r4.z<<2)], 4
229[00000000_00000000] nop
230[66990832_40386001] (nop1) dp2acc.mixed.high r12.z, r0.y, r12.z, r14.x
231[668b8818_00186019] (nop1) dp2acc.mixed.low r6.x, r6.y, r5.w, r6.x
232[66888832_0032e019] (nop3) dp2acc.mixed.low r12.z, r6.y, r4.y, r12.z
233[66888011_40326019] dp2acc.mixed.high r4.y, r6.y, r4.y, r12.z
234[c006002f_04c34027] ldg.a.u32 r11.w, g[r3.y+(r4.w<<2)], 4
235[668b8019_4018e019] (nop2) dp2acc.mixed.high r6.y, r6.y, r5.w, r6.x
236[668a8011_0011601a] dp2acc.mixed.low r4.y, r6.z, r5.y, r4.y
237[66810019_0019e01a] (nop2) dp2acc.mixed.low r6.y, r6.z, r0.z, r6.y
238[668a8015_4011601a] dp2acc.mixed.high r5.y, r6.z, r5.y, r4.y
239[6681001a_4019601a] dp2acc.mixed.high r6.z, r6.z, r0.z, r6.y
240[200cc002_0000001b] mov.u32u32 r0.z, r6.w
241[00000100_00000000] (rpt1)nop
242[669e801a_001a601b] dp2acc.mixed.low r6.z, r6.w, r15.y, r6.z
243[669c8015_00156002] dp2acc.mixed.low r5.y, r0.z, r14.y, r5.y
244[200cc002_0000001b] mov.u32u32 r0.z, r6.w
245[00000000_00000000] nop
246[669e801b_401a601b] dp2acc.mixed.high r6.w, r6.w, r15.y, r6.z
247[c006003a_04c24041] ldg.a.u32 r14.z, g[r2.y+(r8.x<<2)], 4
248[00000000_00000000] nop
249[669c8039_40156002] dp2acc.mixed.high r14.y, r0.z, r14.y, r5.y
250[53900015_1020001c] (sy)and.b r5.y, r7.x, c8.x
251[640e0419_00103002] shrm r6.y, 2, r7.x, r4.x
252[200cc002_0000003b] mov.u32u32 r0.z, r14.w
253[640e041a_00103004] shrm r6.z, 4, r7.x, r4.x
254[668a8039_0039603a] dp2acc.mixed.low r14.y, r14.z, r5.y, r14.y
255[43900036_1020002f] and.b r13.z, r11.w, c8.x
256[640e041c_00103006] shrm r7.x, 6, r7.x, r4.x
257[43900037_1020001d] and.b r13.w, r7.y, c8.x
258[668a8015_4039603a] dp2acc.mixed.high r5.y, r14.z, r5.y, r14.y
259[669b001b_001b603a] dp2acc.mixed.low r6.w, r14.z, r13.z, r6.w
260[6417843e_00103002] shrm r15.z, 2, r11.w, r4.x
261[6417843f_00103004] shrm r15.w, 4, r11.w, r4.x
262[668c8015_00156002] dp2acc.mixed.low r5.y, r0.z, r6.y, r5.y
263[200cc002_0000003b] mov.u32u32 r0.z, r14.w
264[669b003a_401b603a] dp2acc.mixed.high r14.z, r14.z, r13.z, r6.w
265[6417842f_00103006] shrm r11.w, 6, r11.w, r4.x
266[43900038_1020001e] and.b r14.x, r7.z, c8.x
267[668c8019_40156002] dp2acc.mixed.high r6.y, r0.z, r6.y, r5.y
268[c0060015_04c24043] ldg.a.u32 r5.y, g[r2.y+(r8.y<<2)], 4
269[669f003a_003a603b] dp2acc.mixed.low r14.z, r14.w, r15.z, r14.z
270[43900008_10200031] and.b r2.x, r12.y, c8.x
271[640f0401_00103002] shrm r0.y, 2, r7.z, r4.x
272[668d0019_0019603c] dp2acc.mixed.low r6.y, r15.x, r6.z, r6.y
273[669f003b_403a603b] dp2acc.mixed.high r14.w, r14.w, r15.z, r14.z
274[640e843a_00103002] shrm r14.z, 2, r7.y, r4.x
275[6418043e_00103002] shrm r15.z, 2, r12.x, r4.x
276[668d001a_4019603c] dp2acc.mixed.high r6.z, r15.x, r6.z, r6.y
277[669f803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r15.w, r14.w
278[6418840b_00103002] shrm r2.w, 2, r12.y, r4.x
279[6418840c_00103004] shrm r3.x, 4, r12.y, r4.x
280[668e001a_001a603d] dp2acc.mixed.low r6.z, r15.y, r7.x, r6.z
281[669f803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r15.w, r14.w
282[640e843b_00103004] shrm r14.w, 4, r7.y, r4.x
283[640e841d_00103006] shrm r7.y, 6, r7.y, r4.x
284[668e001c_401a603d] dp2acc.mixed.high r7.x, r15.y, r7.x, r6.z
285[6697803c_003c603d] dp2acc.mixed.low r15.x, r15.y, r11.w, r15.x
286[6418043f_00103004] shrm r15.w, 4, r12.x, r4.x
287[640f0402_00103004] shrm r0.z, 4, r7.z, r4.x
288[64188431_00103006] shrm r12.y, 6, r12.y, r4.x
289[6697803d_403c603d] dp2acc.mixed.high r15.y, r15.y, r11.w, r15.x
290[4390003c_10200030] and.b r15.x, r12.x, c8.x
291[64180430_00103006] shrm r12.x, 6, r12.x, r4.x
292[640f041e_00103006] shrm r7.z, 6, r7.z, r4.x
293[43900012_10200032] and.b r4.z, r12.z, c8.x
294[43900039_1020001f] and.b r14.y, r7.w, c8.x
295[640f840f_00103002] shrm r3.w, 2, r7.w, r4.x
296[64190413_00103002] shrm r4.w, 2, r12.z, r4.x
297[640f8411_00103004] shrm r4.y, 4, r7.w, r4.x
298[64190419_00103004] shrm r6.y, 4, r12.z, r4.x
299[640f841f_00103006] shrm r7.w, 6, r7.w, r4.x
300[64190432_00103006] shrm r12.z, 6, r12.z, r4.x
301[769b801c_001c6015] (sy)dp2acc.mixed.low r7.x, r5.y, r13.w, r7.x
302[669e003d_003de015] (nop2) dp2acc.mixed.low r15.y, r5.y, r15.x, r15.y
303[669b8037_401c6015] dp2acc.mixed.high r13.w, r5.y, r13.w, r7.x
304[669e0015_403de015] (nop2) dp2acc.mixed.high r5.y, r5.y, r15.x, r15.y
305[669d0037_00376016] dp2acc.mixed.low r13.w, r5.z, r14.z, r13.w
306[669f0015_0015e016] (nop2) dp2acc.mixed.low r5.y, r5.z, r15.z, r5.y
307[669d003a_40376016] dp2acc.mixed.high r14.z, r5.z, r14.z, r13.w
308[669f0016_4015e016] (nop2) dp2acc.mixed.high r5.z, r5.z, r15.z, r5.y
309[669d803a_003a6017] dp2acc.mixed.low r14.z, r5.w, r14.w, r14.z
310[669f8016_0016e017] (nop2) dp2acc.mixed.low r5.z, r5.w, r15.w, r5.z
311[669d803b_403a6017] dp2acc.mixed.high r14.w, r5.w, r14.w, r14.z
312[669f8017_4016e017] (nop2) dp2acc.mixed.high r5.w, r5.w, r15.w, r5.z
313[668e803b_003b6018] dp2acc.mixed.low r14.w, r6.x, r7.y, r14.w
314[66980017_0017e018] (nop2) dp2acc.mixed.low r5.w, r6.x, r12.x, r5.w
315[668e801d_403b6018] dp2acc.mixed.high r7.y, r6.x, r7.y, r14.w
316[c006003a_04c24045] ldg.a.u32 r14.z, g[r2.y+(r8.z<<2)], 4
317[66980018_40176018] dp2acc.mixed.high r6.x, r6.x, r12.x, r5.w
318[300cc015_0000003a] (sy)mov.u32u32 r5.y, r14.z
319[00000000_00000000] nop
320[669c081d_001d603a] (nop1) dp2acc.mixed.low r7.y, r14.z, r14.x, r7.y
321[66840018_00186015] dp2acc.mixed.low r6.x, r5.y, r2.x, r6.x
322[200cc015_0000003a] mov.u32u32 r5.y, r14.z
323[669c0038_401de03a] (nop2) dp2acc.mixed.high r14.x, r14.z, r14.x, r7.y
324[6684003a_40186015] dp2acc.mixed.high r14.z, r5.y, r2.x, r6.x
325[c0060015_04c24047] ldg.a.u32 r5.y, g[r2.y+(r8.w<<2)], 4
326[66808038_0038e03b] (nop2) dp2acc.mixed.low r14.x, r14.w, r0.y, r14.x
327[6685803a_003a603b] dp2acc.mixed.low r14.z, r14.w, r2.w, r14.z
328[66808001_4038e03b] (nop2) dp2acc.mixed.high r0.y, r14.w, r0.y, r14.x
329[6685803b_403a603b] dp2acc.mixed.high r14.w, r14.w, r2.w, r14.z
330[66810001_0001e03c] (nop2) dp2acc.mixed.low r0.y, r15.x, r0.z, r0.y
331[6686003b_003b603c] dp2acc.mixed.low r14.w, r15.x, r3.x, r14.w
332[66810002_4001e03c] (nop2) dp2acc.mixed.high r0.z, r15.x, r0.z, r0.y
333[6686003c_403b603c] dp2acc.mixed.high r15.x, r15.x, r3.x, r14.w
334[668f0002_0002e03d] (nop2) dp2acc.mixed.low r0.z, r15.y, r7.z, r0.z
335[6698803c_003c603d] dp2acc.mixed.low r15.x, r15.y, r12.y, r15.x
336[668f001e_4002e03d] (nop2) dp2acc.mixed.high r7.z, r15.y, r7.z, r0.z
337[6698803d_403c603d] dp2acc.mixed.high r15.y, r15.y, r12.y, r15.x
338[769c801e_001e6015] (sy)dp2acc.mixed.low r7.z, r5.y, r14.y, r7.z
339[200cc002_00000017] mov.u32u32 r0.z, r5.w
340[00000000_00000000] nop
341[6689003d_003d6015] dp2acc.mixed.low r15.y, r5.y, r4.z, r15.y
342[669c8039_401ee015] (nop2) dp2acc.mixed.high r14.y, r5.y, r14.y, r7.z
343[66890015_403d6015] dp2acc.mixed.high r5.y, r5.y, r4.z, r15.y
344[66878039_0039e016] (nop2) dp2acc.mixed.low r14.y, r5.z, r3.w, r14.y
345[66898015_00156016] dp2acc.mixed.low r5.y, r5.z, r4.w, r5.y
346[6687800f_4039e016] (nop2) dp2acc.mixed.high r3.w, r5.z, r3.w, r14.y
347[66898016_40156016] dp2acc.mixed.high r5.z, r5.z, r4.w, r5.y
348[6688800f_000f6002] dp2acc.mixed.low r3.w, r0.z, r4.y, r3.w
349[200cc002_00000017] mov.u32u32 r0.z, r5.w
350[00000000_00000000] nop
351[668c8816_00166017] (nop1) dp2acc.mixed.low r5.z, r5.w, r6.y, r5.z
352[66888811_400f6002] (nop1) dp2acc.mixed.high r4.y, r0.z, r4.y, r3.w
353[668c8017_40166017] dp2acc.mixed.high r5.w, r5.w, r6.y, r5.z
354[c0060019_04c34029] ldg.a.u32 r6.y, g[r3.y+(r5.x<<2)], 4
355[c0060020_04c34049] ldg.a.u32 r8.x, g[r3.y+(r9.x<<2)], 4
356[00000000_00000000] nop
357[668f8811_00116018] (nop1) dp2acc.mixed.low r4.y, r6.x, r7.w, r4.y
358[66990817_00176018] (nop1) dp2acc.mixed.low r5.w, r6.x, r12.z, r5.w
359[668f881f_40116018] (nop1) dp2acc.mixed.high r7.w, r6.x, r7.w, r4.y
360[66990018_40176018] dp2acc.mixed.high r6.x, r6.x, r12.z, r5.w
361[c006002f_04c2404b] ldg.a.u32 r11.w, g[r2.y+(r9.y<<2)], 4
362[00001000_00000000] (ss)nop
363[c0060011_04c2404d] ldg.a.u32 r4.y, g[r2.y+(r9.z<<2)], 4
364[53900036_10200019] (sy)and.b r13.z, r6.y, c8.x
365[640c843a_00103002] shrm r14.z, 2, r6.y, r4.x
366[4390003c_10200020] and.b r15.x, r8.x, c8.x
367[200cc001_00000030] mov.u32u32 r0.y, r12.x
368[669b001f_001f602f] dp2acc.mixed.low r7.w, r11.w, r13.z, r7.w
369[640c843b_00103004] shrm r14.w, 4, r6.y, r4.x
370[669e0018_0018602f] dp2acc.mixed.low r6.x, r11.w, r15.x, r6.x
371[64100402_00103004] shrm r0.z, 4, r8.x, r4.x
372[669b0036_401f602f] dp2acc.mixed.high r13.z, r11.w, r13.z, r7.w
373[640c8419_00103006] shrm r6.y, 6, r6.y, r4.x
374[669e002f_4018602f] dp2acc.mixed.high r11.w, r11.w, r15.x, r6.x
375[4390003d_10200021] and.b r15.y, r8.y, c8.x
376[669d0036_00366001] dp2acc.mixed.low r13.z, r0.y, r14.z, r13.z
377[200cc001_00000030] mov.u32u32 r0.y, r12.x
378[43900037_1020001a] and.b r13.w, r6.z, c8.x
379[640d0415_00103002] shrm r5.y, 2, r6.z, r4.x
380[640d0416_00103004] shrm r5.z, 4, r6.z, r4.x
381[669d003a_40366001] dp2acc.mixed.high r14.z, r0.y, r14.z, r13.z
382[64100401_00103002] shrm r0.y, 2, r8.x, r4.x
383[64100420_00103006] shrm r8.x, 6, r8.x, r4.x
384[64108417_00103002] shrm r5.w, 2, r8.y, r4.x
385[669d803a_003a6031] dp2acc.mixed.low r14.z, r12.y, r14.w, r14.z
386[6680802f_002f6030] dp2acc.mixed.low r11.w, r12.x, r0.y, r11.w
387[64108418_00103004] shrm r6.x, 4, r8.y, r4.x
388[640d041a_00103006] shrm r6.z, 6, r6.z, r4.x
389[669d803b_403a6031] dp2acc.mixed.high r14.w, r12.y, r14.w, r14.z
390[66808030_402f6030] dp2acc.mixed.high r12.x, r12.x, r0.y, r11.w
391[200cc001_00000014] mov.u32u32 r0.y, r5.x
392[43900038_1020001b] and.b r14.x, r6.w, c8.x
393[668c803b_003b6032] dp2acc.mixed.low r14.w, r12.z, r6.y, r14.w
394[66810030_00306031] dp2acc.mixed.low r12.x, r12.y, r0.z, r12.x
395[64108421_00103006] shrm r8.y, 6, r8.y, r4.x
396[640d841d_00103002] shrm r7.y, 2, r6.w, r4.x
397[668c8019_403b6032] dp2acc.mixed.high r6.y, r12.z, r6.y, r14.w
398[66810031_40306031] dp2acc.mixed.high r12.y, r12.y, r0.z, r12.x
399[200cc002_00000011] mov.u32u32 r0.z, r4.y
400[4390003e_10200022] and.b r15.z, r8.z, c8.x
401[640d841e_00103004] shrm r7.z, 4, r6.w, r4.x
402[66900031_00316032] dp2acc.mixed.low r12.y, r12.z, r8.x, r12.y
403[669b8019_00196002] dp2acc.mixed.low r6.y, r0.z, r13.w, r6.y
404[200cc002_00000011] mov.u32u32 r0.z, r4.y
405[6411041f_00103002] shrm r7.w, 2, r8.z, r4.x
406[66900032_40316032] dp2acc.mixed.high r12.z, r12.z, r8.x, r12.y
407[640d841b_00103006] shrm r6.w, 6, r6.w, r4.x
408[669b8037_40196002] dp2acc.mixed.high r13.w, r0.z, r13.w, r6.y
409[64110420_00103004] shrm r8.x, 4, r8.z, r4.x
410[669e8032_00326011] dp2acc.mixed.low r12.z, r4.y, r15.y, r12.z
411[64110422_00103006] shrm r8.z, 6, r8.z, r4.x
412[668a8037_00376012] dp2acc.mixed.low r13.w, r4.z, r5.y, r13.w
413[43900039_1020001c] and.b r14.y, r7.x, c8.x
414[669e8011_40326011] dp2acc.mixed.high r4.y, r4.y, r15.y, r12.z
415[c0060030_04c2404f] ldg.a.u32 r12.x, g[r2.y+(r9.w<<2)], 4
416[c006003a_04c24051] ldg.a.u32 r14.z, g[r2.y+(r10.x<<2)], 4
417[4390003f_10200023] and.b r15.w, r8.w, c8.x
418[668a8015_40376012] dp2acc.mixed.high r5.y, r4.z, r5.y, r13.w
419[640e0424_00103002] shrm r9.x, 2, r7.x, r4.x
420[668b8011_00116012] dp2acc.mixed.low r4.y, r4.z, r5.w, r4.y
421[64118426_00103002] shrm r9.z, 2, r8.w, r4.x
422[668b0015_00156013] dp2acc.mixed.low r5.y, r4.w, r5.z, r5.y
423[640e0425_00103004] shrm r9.y, 4, r7.x, r4.x
424[668b8012_40116012] dp2acc.mixed.high r4.z, r4.z, r5.w, r4.y
425[6411842f_00103004] shrm r11.w, 4, r8.w, r4.x
426[668b0016_40156013] dp2acc.mixed.high r5.z, r4.w, r5.z, r5.y
427[640e041c_00103006] shrm r7.x, 6, r7.x, r4.x
428[668c0012_00126013] dp2acc.mixed.low r4.z, r4.w, r6.x, r4.z
429[64118423_00103006] shrm r8.w, 6, r8.w, r4.x
430[668d0016_00166001] dp2acc.mixed.low r5.z, r0.y, r6.z, r5.z
431[200cc001_00000014] mov.u32u32 r0.y, r5.x
432[668c0013_4012e013] (nop2) dp2acc.mixed.high r4.w, r4.w, r6.x, r4.z
433[668d001a_40166001] dp2acc.mixed.high r6.z, r0.y, r6.z, r5.z
434[66908813_0013e014] (nop3) dp2acc.mixed.low r4.w, r5.x, r8.y, r4.w
435[66908014_40136014] dp2acc.mixed.high r5.x, r5.x, r8.y, r4.w
436[300cc001_00000030] (sy)mov.u32u32 r0.y, r12.x
437[00000200_00000000] (rpt2)nop
438[669c001a_001a6001] dp2acc.mixed.low r6.z, r0.y, r14.x, r6.z
439[200cc001_00000030] mov.u32u32 r0.y, r12.x
440[00000200_00000000] (rpt2)nop
441[669c0038_401a6001] dp2acc.mixed.high r14.x, r0.y, r14.x, r6.z
442[200cc001_00000030] mov.u32u32 r0.y, r12.x
443[00000100_00000000] (rpt1)nop
444[668e8038_00386031] dp2acc.mixed.low r14.x, r12.y, r7.y, r14.x
445[669f0014_00146001] dp2acc.mixed.low r5.x, r0.y, r15.z, r5.x
446[200cc001_00000030] mov.u32u32 r0.y, r12.x
447[00000000_00000000] nop
448[668e881d_40386031] (nop1) dp2acc.mixed.high r7.y, r12.y, r7.y, r14.x
449[669f0030_40146001] dp2acc.mixed.high r12.x, r0.y, r15.z, r5.x
450[c0060011_04c34053] ldg.a.u32 r4.y, g[r3.y+(r10.y<<2)], 4
451[c0060015_04c34055] ldg.a.u32 r5.y, g[r3.y+(r10.z<<2)], 4
452[00000000_00000000] nop
453[668f081d_001d6032] (nop1) dp2acc.mixed.low r7.y, r12.z, r7.z, r7.y
454[668f8830_00306031] (nop1) dp2acc.mixed.low r12.x, r12.y, r7.w, r12.x
455[668f081e_401d6032] (nop1) dp2acc.mixed.high r7.z, r12.z, r7.z, r7.y
456[668f8831_40306031] (nop1) dp2acc.mixed.high r12.y, r12.y, r7.w, r12.x
457[668d881e_001e6033] (nop1) dp2acc.mixed.low r7.z, r12.w, r6.w, r7.z
458[66900831_00316032] (nop1) dp2acc.mixed.low r12.y, r12.z, r8.x, r12.y
459[668d881b_401e6033] (nop1) dp2acc.mixed.high r6.w, r12.w, r6.w, r7.z
460[66900032_40316032] dp2acc.mixed.high r12.z, r12.z, r8.x, r12.y
461[c006001d_04c24057] ldg.a.u32 r7.y, g[r2.y+(r10.w<<2)], 4
462[00000000_00000000] nop
463[669c881b_001b603a] (nop1) dp2acc.mixed.low r6.w, r14.z, r14.y, r6.w
464[66910832_00326033] (nop1) dp2acc.mixed.low r12.z, r12.w, r8.z, r12.z
465[669c8839_401b603a] (nop1) dp2acc.mixed.high r14.y, r14.z, r14.y, r6.w
466[66910833_40326033] (nop1) dp2acc.mixed.high r12.w, r12.w, r8.z, r12.z
467[66920839_0039603b] (nop1) dp2acc.mixed.low r14.y, r14.w, r9.x, r14.y
468[669f8833_0033603a] (nop1) dp2acc.mixed.low r12.w, r14.z, r15.w, r12.w
469[66920824_4039603b] (nop1) dp2acc.mixed.high r9.x, r14.w, r9.x, r14.y
470[669f803a_4033603a] dp2acc.mixed.high r14.z, r14.z, r15.w, r12.w
471[c0060030_04c24059] ldg.a.u32 r12.x, g[r2.y+(r11.x<<2)], 4
472[00000000_00000000] nop
473[66928824_0024603c] (nop1) dp2acc.mixed.low r9.x, r15.x, r9.y, r9.x
474[6693083a_003a603b] (nop1) dp2acc.mixed.low r14.z, r14.w, r9.z, r14.z
475[66928825_4024603c] (nop1) dp2acc.mixed.high r9.y, r15.x, r9.y, r9.x
476[6693083b_403a603b] (nop1) dp2acc.mixed.high r14.w, r14.w, r9.z, r14.z
477[668e0825_0025603d] (nop1) dp2acc.mixed.low r9.y, r15.y, r7.x, r9.y
478[6697883b_003b603c] (nop1) dp2acc.mixed.low r14.w, r15.x, r11.w, r14.w
479[668e081c_4025603d] (nop1) dp2acc.mixed.high r7.x, r15.y, r7.x, r9.y
480[6697883c_403be03c] (nop3) dp2acc.mixed.high r15.x, r15.x, r11.w, r14.w
481[6691883c_003ce03d] (nop3) dp2acc.mixed.low r15.x, r15.y, r8.w, r15.x
482[6691803d_403c603d] dp2acc.mixed.high r15.y, r15.y, r8.w, r15.x
483[53900021_10200011] (sy)and.b r8.y, r4.y, c8.x
484[43900027_10200015] and.b r9.w, r5.y, c8.x
485[200cc002_0000001d] mov.u32u32 r0.z, r7.y
486[640a842b_00103002] shrm r10.w, 2, r5.y, r4.x
487[6690801c_001c601d] dp2acc.mixed.low r7.x, r7.y, r8.y, r7.x
488[64088425_00103002] shrm r9.y, 2, r4.y, r4.x
489[6693803d_003d6002] dp2acc.mixed.low r15.y, r0.z, r9.w, r15.y
490[200cc002_0000001d] mov.u32u32 r0.z, r7.y
491[66908021_401c601d] dp2acc.mixed.high r8.y, r7.y, r8.y, r7.x
492[64088426_00103004] shrm r9.z, 4, r4.y, r4.x
493[640a842f_00103004] shrm r11.w, 4, r5.y, r4.x
494[6693801d_403d6002] dp2acc.mixed.high r7.y, r0.z, r9.w, r15.y
495[66928021_0021601e] dp2acc.mixed.low r8.y, r7.z, r9.y, r8.y
496[64088411_00103006] shrm r4.y, 6, r4.y, r4.x
497[640a8415_00103006] shrm r5.y, 6, r5.y, r4.x
498[6695801d_001d601e] dp2acc.mixed.low r7.y, r7.z, r10.w, r7.y
499[66928025_4021601e] dp2acc.mixed.high r9.y, r7.z, r9.y, r8.y
500[43900028_10200016] and.b r10.x, r5.z, c8.x
501[43900022_10200012] and.b r8.z, r4.z, c8.x
502[6695801e_401d601e] dp2acc.mixed.high r7.z, r7.z, r10.w, r7.y
503[66930025_0025601f] dp2acc.mixed.low r9.y, r7.w, r9.z, r9.y
504[200cc00b_00000030] mov.u32u32 r2.w, r12.x
505[64090436_00103002] shrm r13.z, 2, r4.z, r4.x
506[6697801e_001e601f] dp2acc.mixed.low r7.z, r7.w, r11.w, r7.z
507[66930026_4025601f] dp2acc.mixed.high r9.z, r7.w, r9.z, r9.y
508[64090437_00103004] shrm r13.w, 4, r4.z, r4.x
509[64090412_00103006] shrm r4.z, 6, r4.z, r4.x
510[6697801f_401e601f] dp2acc.mixed.high r7.w, r7.w, r11.w, r7.z
511[66888026_00266020] dp2acc.mixed.low r9.z, r8.x, r4.y, r9.z
512[43900023_10200013] and.b r8.w, r4.w, c8.x
513[640a043e_00103002] shrm r15.z, 2, r5.x, r4.x
514[668a801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r5.y, r7.w
515[66888011_40266020] dp2acc.mixed.high r4.y, r8.x, r4.y, r9.z
516[640b0438_00103002] shrm r14.x, 2, r5.z, r4.x
517[43900029_10200017] and.b r10.y, r5.w, c8.x
518[668a8020_401f6020] dp2acc.mixed.high r8.x, r8.x, r5.y, r7.w
519[66910011_00116030] dp2acc.mixed.low r4.y, r12.x, r8.z, r4.y
520[4390002a_10200018] and.b r10.z, r6.x, c8.x
521[640c0401_00103002] shrm r0.y, 2, r6.x, r4.x
522[66940020_0020600b] dp2acc.mixed.low r8.x, r2.w, r10.x, r8.x
523[200cc00b_00000030] mov.u32u32 r2.w, r12.x
524[66910022_40116030] dp2acc.mixed.high r8.z, r12.x, r8.z, r4.y
525[640b0439_00103004] shrm r14.y, 4, r5.z, r4.x
526[640a043f_00103004] shrm r15.w, 4, r5.x, r4.x
527[66940030_4020600b] dp2acc.mixed.high r12.x, r2.w, r10.x, r8.x
528[c006000b_04c2405b] ldg.a.u32 r2.w, g[r2.y+(r11.y<<2)], 4
529[669b0022_00226031] dp2acc.mixed.low r8.z, r12.y, r13.z, r8.z
530[43900024_10200014] and.b r9.x, r5.x, c8.x
531[6409843a_00103002] shrm r14.z, 2, r4.w, r4.x
532[6409843b_00103004] shrm r14.w, 4, r4.w, r4.x
533[669b0036_40226031] dp2acc.mixed.high r13.z, r12.y, r13.z, r8.z
534[640b843c_00103002] shrm r15.x, 2, r5.w, r4.x
535[640c0402_00103004] shrm r0.z, 4, r6.x, r4.x
536[640b843d_00103004] shrm r15.y, 4, r5.w, r4.x
537[669b8036_00366032] dp2acc.mixed.low r13.z, r12.z, r13.w, r13.z
538[640b0416_00103006] shrm r5.z, 6, r5.z, r4.x
539[640a0414_00103006] shrm r5.x, 6, r5.x, r4.x
540[64098413_00103006] shrm r4.w, 6, r4.w, r4.x
541[669b8037_40366032] dp2acc.mixed.high r13.w, r12.z, r13.w, r13.z
542[640c0418_00103006] shrm r6.x, 6, r6.x, r4.x
543[640b8417_00103006] shrm r5.w, 6, r5.w, r4.x
544[669c0030_00306031] dp2acc.mixed.low r12.x, r12.y, r14.x, r12.x
545[66890037_0037e033] (nop2) dp2acc.mixed.low r13.w, r12.w, r4.z, r13.w
546[669c0031_40306031] dp2acc.mixed.high r12.y, r12.y, r14.x, r12.x
547[66890012_4037e033] (nop2) dp2acc.mixed.high r4.z, r12.w, r4.z, r13.w
548[669c8831_0031e032] (nop3) dp2acc.mixed.low r12.y, r12.z, r14.y, r12.y
549[669c8832_4031e032] (nop3) dp2acc.mixed.high r12.z, r12.z, r14.y, r12.y
550[668b0832_0032e033] (nop3) dp2acc.mixed.low r12.z, r12.w, r5.z, r12.z
551[668b0033_40326033] dp2acc.mixed.high r12.w, r12.w, r5.z, r12.z
552[76918012_0012600b] (sy)dp2acc.mixed.low r4.z, r2.w, r8.w, r4.z
553[200cc008_0000000b] mov.u32u32 r2.x, r2.w
554[00000100_00000000] (rpt1)nop
555[66918023_4012600b] dp2acc.mixed.high r8.w, r2.w, r8.w, r4.z
556[c006000f_04c2405d] ldg.a.u32 r3.w, g[r2.y+(r11.z<<2)], 4
557[66948033_00336008] dp2acc.mixed.low r12.w, r2.x, r10.y, r12.w
558[200cc008_0000000b] mov.u32u32 r2.x, r2.w
559[00000000_00000000] nop
560[669d0823_0023600c] (nop1) dp2acc.mixed.low r8.w, r3.x, r14.z, r8.w
561[6694880b_40336008] (nop1) dp2acc.mixed.high r2.w, r2.x, r10.y, r12.w
562[669d083a_4023600c] (nop1) dp2acc.mixed.high r14.z, r3.x, r14.z, r8.w
563[669e080b_000b600c] (nop1) dp2acc.mixed.low r2.w, r3.x, r15.x, r2.w
564[669d883a_003a600d] (nop1) dp2acc.mixed.low r14.z, r3.y, r14.w, r14.z
565[669e080c_400b600c] (nop1) dp2acc.mixed.high r3.x, r3.x, r15.x, r2.w
566[669d883b_403a600d] (nop1) dp2acc.mixed.high r14.w, r3.y, r14.w, r14.z
567[669e880c_000c600d] (nop1) dp2acc.mixed.low r3.x, r3.y, r15.y, r3.x
568[6689883b_003b600e] (nop1) dp2acc.mixed.low r14.w, r3.z, r4.w, r14.w
569[669e880d_400c600d] (nop1) dp2acc.mixed.high r3.y, r3.y, r15.y, r3.x
570[66898813_403b600e] (nop1) dp2acc.mixed.high r4.w, r3.z, r4.w, r14.w
571[668b880d_000de00e] (nop3) dp2acc.mixed.low r3.y, r3.z, r5.w, r3.y
572[668b800e_400d600e] dp2acc.mixed.high r3.z, r3.z, r5.w, r3.y
573[76920013_0013600f] (sy)dp2acc.mixed.low r4.w, r3.w, r9.x, r4.w
574[200cc009_00000010] mov.u32u32 r2.y, r4.x
575[00000000_00000000] nop
576[6695000e_000e600f] dp2acc.mixed.low r3.z, r3.w, r10.z, r3.z
577[66920024_4013e00f] (nop2) dp2acc.mixed.high r9.x, r3.w, r9.x, r4.w
578[6695000f_400e600f] dp2acc.mixed.high r3.w, r3.w, r10.z, r3.z
579[669f0024_00246009] dp2acc.mixed.low r9.x, r2.y, r15.z, r9.x
580[200cc009_00000010] mov.u32u32 r2.y, r4.x
581[00000000_00000000] nop
582[6680880f_000f6010] (nop1) dp2acc.mixed.low r3.w, r4.x, r0.y, r3.w
583[669f083e_40246009] (nop1) dp2acc.mixed.high r15.z, r2.y, r15.z, r9.x
584[66808810_400f6010] (nop1) dp2acc.mixed.high r4.x, r4.x, r0.y, r3.w
585[669f883e_003e6011] (nop1) dp2acc.mixed.low r15.z, r4.y, r15.w, r15.z
586[66810810_00106011] (nop1) dp2acc.mixed.low r4.x, r4.y, r0.z, r4.x
587[669f883f_403e6011] (nop1) dp2acc.mixed.high r15.w, r4.y, r15.w, r15.z
588[66810811_40106011] (nop1) dp2acc.mixed.high r4.y, r4.y, r0.z, r4.x
589[668a083f_003f6012] (nop1) dp2acc.mixed.low r15.w, r4.z, r5.x, r15.w
590[668c0811_00116012] (nop1) dp2acc.mixed.low r4.y, r4.z, r6.x, r4.y
591[668a0814_403f6012] (nop1) dp2acc.mixed.high r5.x, r4.z, r5.x, r15.w
592[668c0812_40116012] (nop1) dp2acc.mixed.high r4.z, r4.z, r6.x, r4.y
593[42500814_00d80014] (nop1) sub.u r5.x, r5.x, r54.x
594[42500812_00d80012] (nop1) sub.u r4.z, r4.z, r54.x
595[20144014_00000014] cov.s32f32 r5.x, r5.x
596[00000000_00000000] nop
597[20144012_00000012] cov.s32f32 r4.z, r4.z
598[00000000_00000000] nop
599[639a0807_00070014] (nop1) mad.f32 r1.w, r5.x, r13.x, r1.w
600[639a8006_00060012] mad.f32 r1.z, r4.z, r13.y, r1.z
601[01000000_fffffdb9] jump #l18
602[202cc013_00000006] l602:
602[202cc013_00000006] mov.u32u32 r4.w, c1.z
603[202cc014_00000007] mov.u32u32 r5.x, c1.w
604[42180805_20010005] (nop3) add.u r1.y, r1.y, 1
605[429008f8_100a0005] (nop1) cmps.u.lt p0.x, r1.y, c2.z
606[c0d62700_0180100e] stg.a.u32 g[r4.w+(r0.x<<3)], r1.w, 1
607[00000400_00000000] (rpt4)nop
608[06820000_00000000] predt
609[202cc015_00000006] mov.u32u32 r5.y, c1.z
610[202cc016_00000007] mov.u32u32 r5.z, c1.w
611[00000500_00000000] (rpt5)nop
612[c0d62b00_0180120c] stg.a.u32 g[r5.y+(((r0.x<<1)+1)<<2)], r1.z, 1
613[07820000_00000000] prede
614[08000600_00000000] l614:
614[08000600_00000000] (jp)(rpt6)nop
615[03000000_00000000] end
616[00000000_00000000] nop
617[00000000_00000000] nop
618[00000000_00000000] nop
619[00000000_00000000] nop
620[00000000_00000000] nop
621[00000000_00000000] nop
622[00000000_00000000] nop
623[00000000_00000000] nop
