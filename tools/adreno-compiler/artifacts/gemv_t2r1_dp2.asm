  0[46d000c0_200600c0] shl.b r48.x, r48.x, 6
  1[20244003_00000008] mov.f32f32 r0.w, c2.x
  2[204cc004_00000000] mov.u32u32 r1.x, 0
  3[42181800_000000c0] (ss)(nop3) add.u r0.x, r48.x, r0.x
  4[429808f8_100a0000] (nop3) cmps.u.lt p0.x, r0.x, c2.z
  5[00000200_00000000] (rpt2)nop
  6[00900000_00000150] br !p0.x, #l342
  7[204cc0c3_00000000] mov.u32u32 r48.w, 0
  8[42100000_00001009] add.u r0.x, c2.y, r0.x
  9[204cc005_00000000] mov.u32u32 r1.y, 0
 10[429340c8_100800c3] l10:
 10[429340c8_100800c3] cmps.u.ge hr50.x, r48.w, c2.x
 11[42ad18f8_200000c8] (ss)(nop3) cmps.s.ne p0.x, hr50.x, h(0)
 12[00000200_00000000] (rpt2)nop
 13[00800000_00000145] br p0.x, #l338
 14[46f000c5_201000c3] shr.b r49.y, r48.w, 16
 15[465000c6_204900c3] mull.u r49.z, r48.w, 73
 16[465000c5_00c52049] mull.u r49.y, 73, r49.y
 17[46d000c5_201000c5] shl.b r49.y, r49.y, 16
 18[421000c5_00c600c5] add.u r49.y, r49.y, r49.z
 19[202cc007_00000004] mov.u32u32 r1.w, c1.x
 20[202cc008_00000005] mov.u32u32 r2.x, c1.y
 21[46500006_10080000] mull.u r1.z, r0.x, c2.x
 22[202cc009_00000000] mov.u32u32 r2.y, c0.x
 23[61818006_00060000] madsh.m16 r1.z, r0.x, r0.w, r1.z
 24[202cc00a_00000001] mov.u32u32 r2.z, c0.y
 25[42101012_204100c5] (ss)add.u r4.z, r49.y, 65
 26[42100013_204500c5] add.u r4.w, r49.y, 69
 27[61800006_00061008] madsh.m16 r1.z, c2.x, r0.x, r1.z
 28[202cc00b_00000002] mov.u32u32 r2.w, c0.z
 29[202cc00c_00000003] mov.u32u32 r3.x, c0.w
 30[200cc014_000000c5] mov.u32u32 r5.x, r49.y
 31[42100006_00c30006] add.u r1.z, r1.z, r48.w
 32[c0060019_04c1c025] ldg.a.u32 r6.y, g[r1.w+(r4.z<<2)], 4
 33[421000c3_200100c3] add.u r48.w, r48.w, 1
 34[42100015_200100c5] add.u r5.y, r49.y, 1
 35[c0060029_04c1c027] ldg.a.u32 r10.y, g[r1.w+(r4.w<<2)], 4
 36[42100016_200500c5] add.u r5.z, r49.y, 5
 37[204cc00e_03030303] mov.u32u32 r3.z, 0x3030303
 38[46d0000d_20040006] shl.b r3.y, r1.z, 4
 39[42100017_00c52009] add.u r5.w, 9, r49.y
 40[c006002d_01c1c029] ldg.a.u32 r11.y, g[r1.w+(r5.x<<2)], 1
 41[42100018_00c5200d] add.u r6.x, 13, r49.y
 42[c006002e_01c2400d] ldg.a.u32 r11.z, g[r2.y+(r1.z<<2)], 1
 43[4210001d_00c52011] add.u r7.y, 17, r49.y
 44[42100011_200c000d] add.u r4.y, r3.y, 12
 45[4210000f_2004000d] add.u r3.w, r3.y, 4
 46[4210001e_00c52015] add.u r7.z, 21, r49.y
 47[4210001f_00c52019] add.u r7.w, 25, r49.y
 48[200cd006_00000011] (ss)mov.u32u32 r1.z, r4.y
 49[42100010_2008000d] add.u r4.x, r3.y, 8
 50[42100020_00c5201d] add.u r8.x, 29, r49.y
 51[42100021_00c52021] add.u r8.y, 33, r49.y
 52[42100022_00c52025] add.u r8.z, 37, r49.y
 53[42100023_00c52029] add.u r8.w, 41, r49.y
 54[42100024_00c5202d] add.u r9.x, 45, r49.y
 55[42100025_00c52031] add.u r9.y, 49, r49.y
 56[42100026_00c52035] add.u r9.z, 53, r49.y
 57[42100027_00c52039] add.u r9.w, 57, r49.y
 58[42100028_00c5203d] add.u r10.x, 61, r49.y
 59[300cc0c7_00000019] (sy)mov.u32u32 r49.w, r6.y
 60[200cc0c8_0000001a] mov.u32u32 r50.x, r6.z
 61[200cc0c9_0000001b] mov.u32u32 r50.y, r6.w
 62[200cc0ca_0000001c] mov.u32u32 r50.z, r7.x
 63[200cc0cb_00000029] mov.u32u32 r50.w, r10.y
 64[200cc0cc_0000002a] mov.u32u32 r51.x, r10.z
 65[200cc0cd_0000002b] mov.u32u32 r51.y, r10.w
 66[200cc0ce_0000002c] mov.u32u32 r51.z, r11.x
 67[4070002e_002d002e] mul.f r11.z, r11.z, r11.y
 68[00001000_00000000] (ss)nop
 69[c0060019_04c2c01b] ldg.a.u32 r6.y, g[r2.w+(r3.y<<2)], 4
 70[c0060029_04c1c02b] ldg.a.u32 r10.y, g[r1.w+(r5.y<<2)], 4
 71[46d000cf_201000c7] shl.b r51.w, r49.w, 16
 72[471000d3_201000c7] ashr.b r52.w, r49.w, 16
 73[46d000d0_201000c8] shl.b r52.x, r50.x, 16
 74[471000d4_201000c8] ashr.b r53.x, r50.x, 16
 75[46d000d1_201000c9] shl.b r52.y, r50.y, 16
 76[471000d5_201000c9] ashr.b r53.y, r50.y, 16
 77[46d000d2_201000ca] shl.b r52.z, r50.z, 16
 78[471000d6_201000ca] ashr.b r53.z, r50.z, 16
 79[46d000db_201000cb] shl.b r54.w, r50.w, 16
 80[471000c4_201000cb] ashr.b r49.x, r50.w, 16
 81[46d000dc_201000cc] shl.b r55.x, r51.x, 16
 82[471000c5_201000cc] ashr.b r49.y, r51.x, 16
 83[46d000dd_201000cd] shl.b r55.y, r51.y, 16
 84[471000c6_201000cd] ashr.b r49.z, r51.y, 16
 85[46d000de_201000ce] shl.b r55.z, r51.z, 16
 86[471000d7_201000cf] ashr.b r53.w, r51.w, 16
 87[471000c7_201000ce] ashr.b r49.w, r51.z, 16
 88[47100ad8_201000d0] (rpt2)ashr.b r54.x, (r)r52.x, 16
 89[47100bc8_201000db] (rpt3)ashr.b r50.x, (r)r54.w, 16
 90[421000d7_00d300d7] add.u r53.w, r53.w, r52.w
 91[421000d7_00d800d7] add.u r53.w, r53.w, r54.x
 92[421000d7_00d400d7] add.u r53.w, r53.w, r53.x
 93[421000d7_00d900d7] add.u r53.w, r53.w, r54.y
 94[421000d7_00d500d7] add.u r53.w, r53.w, r53.y
 95[421000d7_00da00d7] add.u r53.w, r53.w, r54.z
 96[421000d7_00d600d7] add.u r53.w, r53.w, r53.z
 97[421000d7_00c800d7] add.u r53.w, r53.w, r50.x
 98[421000d7_00c400d7] add.u r53.w, r53.w, r49.x
 99[421000d7_00c900d7] add.u r53.w, r53.w, r50.y
100[421000d7_00c500d7] add.u r53.w, r53.w, r49.y
101[421000d7_00ca00d7] add.u r53.w, r53.w, r50.z
102[421000d7_00c600d7] add.u r53.w, r53.w, r49.z
103[421000d7_00cb00d7] add.u r53.w, r53.w, r50.w
104[421000d7_00c700d7] add.u r53.w, r53.w, r49.w
105[53900012_10100019] (sy)and.b r4.z, r6.y, c4.x
106[640c842d_000e3002] shrm r11.y, 2, r6.y, r3.z
107[640c842f_000e3004] shrm r11.w, 4, r6.y, r3.z
108[640c8419_000e3006] shrm r6.y, 6, r6.y, r3.z
109[66890001_00046029] dp2acc.mixed.low r0.y, r10.y, r4.z, r1.x
110[640e0402_000eb004] (nop2) shrm r0.z, 4, r7.x, r3.z
111[66890029_40016029] dp2acc.mixed.high r10.y, r10.y, r4.z, r0.y
112[c0060012_04c1c02d] ldg.a.u32 r4.z, g[r1.w+(r5.z<<2)], 4
113[43901016_1010001a] (ss)and.b r5.z, r6.z, c4.x
114[640e0c01_000e3002] (nop1) shrm r0.y, 2, r7.x, r3.z
115[66968829_0029e02a] (nop3) dp2acc.mixed.low r10.y, r10.z, r11.y, r10.y
116[6696802a_4029602a] dp2acc.mixed.high r10.z, r10.z, r11.y, r10.y
117[640d0429_000e3004] shrm r10.y, 4, r6.z, r3.z
118[640d8c2d_000e3004] (nop1) shrm r11.y, 4, r6.w, r3.z
119[6697882a_002ae02b] (nop3) dp2acc.mixed.low r10.z, r10.w, r11.w, r10.z
120[6697802b_402a602b] dp2acc.mixed.high r10.w, r10.w, r11.w, r10.z
121[4390002a_1010001b] and.b r10.z, r6.w, c4.x
122[4390002f_1010001c] and.b r11.w, r7.x, c4.x
123[640e041c_000e3006] shrm r7.x, 6, r7.x, r3.z
124[668c882b_002be02c] (nop3) dp2acc.mixed.low r10.w, r11.x, r6.y, r10.w
125[668c802c_402b602c] dp2acc.mixed.high r11.x, r11.x, r6.y, r10.w
126[640d0419_000e3002] shrm r6.y, 2, r6.z, r3.z
127[640d041a_000e3006] shrm r6.z, 6, r6.z, r3.z
128[640d842b_000e3002] shrm r10.w, 2, r6.w, r3.z
129[640d841b_000e3006] shrm r6.w, 6, r6.w, r3.z
130[300cc009_00000012] (sy)mov.u32u32 r2.y, r4.z
131[00000200_00000000] (rpt2)nop
132[668b002c_002c6009] dp2acc.mixed.low r11.x, r2.y, r5.z, r11.x
133[200cc009_00000012] mov.u32u32 r2.y, r4.z
134[00000200_00000000] (rpt2)nop
135[668b0812_402ce009] (nop3) dp2acc.mixed.high r4.z, r2.y, r5.z, r11.x
136[668c8812_0012e013] (nop3) dp2acc.mixed.low r4.z, r4.w, r6.y, r4.z
137[668c8813_4012e013] (nop3) dp2acc.mixed.high r4.w, r4.w, r6.y, r4.z
138[66948813_0013e014] (nop3) dp2acc.mixed.low r4.w, r5.x, r10.y, r4.w
139[66948814_4013e014] (nop3) dp2acc.mixed.high r5.x, r5.x, r10.y, r4.w
140[668d0814_0014e015] (nop3) dp2acc.mixed.low r5.x, r5.y, r6.z, r5.x
141[668d0015_40146015] dp2acc.mixed.high r5.y, r5.y, r6.z, r5.x
142[c0060011_04c1c02f] ldg.a.u32 r4.y, g[r1.w+(r5.w<<2)], 4
143[00000200_00000000] (rpt2)nop
144[76950815_0015e011] (sy)(nop3) dp2acc.mixed.low r5.y, r4.y, r10.z, r5.y
145[66950011_40156011] dp2acc.mixed.high r4.y, r4.y, r10.z, r5.y
146[c0060015_04c1c031] ldg.a.u32 r5.y, g[r1.w+(r6.x<<2)], 4
147[00000200_00000000] (rpt2)nop
148[66958811_0011e012] (nop3) dp2acc.mixed.low r4.y, r4.z, r10.w, r4.y
149[66958812_4011e012] (nop3) dp2acc.mixed.high r4.z, r4.z, r10.w, r4.y
150[66968812_0012e013] (nop3) dp2acc.mixed.low r4.z, r4.w, r11.y, r4.z
151[66968813_4012e013] (nop3) dp2acc.mixed.high r4.w, r4.w, r11.y, r4.z
152[668d8813_0013e014] (nop3) dp2acc.mixed.low r4.w, r5.x, r6.w, r4.w
153[668d8814_4013e014] (nop3) dp2acc.mixed.high r5.x, r5.x, r6.w, r4.w
154[76978814_0014e015] (sy)(nop3) dp2acc.mixed.low r5.x, r5.y, r11.w, r5.x
155[66978815_4014e015] (nop3) dp2acc.mixed.high r5.y, r5.y, r11.w, r5.x
156[66808815_0015e016] (nop3) dp2acc.mixed.low r5.y, r5.z, r0.y, r5.y
157[66808016_40156016] dp2acc.mixed.high r5.z, r5.z, r0.y, r5.y
158[200cc001_00000010] mov.u32u32 r0.y, r4.x
159[00000100_00000000] (rpt1)nop
160[66810816_0016e017] (nop3) dp2acc.mixed.low r5.z, r5.w, r0.z, r5.z
161[66810817_4016e017] (nop3) dp2acc.mixed.high r5.w, r5.w, r0.z, r5.z
162[668e0817_0017e018] (nop3) dp2acc.mixed.low r5.w, r6.x, r7.x, r5.w
163[668e0018_40176018] dp2acc.mixed.high r6.x, r6.x, r7.x, r5.w
164[c0060019_04c2c01f] ldg.a.u32 r6.y, g[r2.w+(r3.w<<2)], 4
165[c0060029_04c1c03b] ldg.a.u32 r10.y, g[r1.w+(r7.y<<2)], 4
166[53900011_10100019] (sy)and.b r4.y, r6.y, c4.x
167[640c8415_000e3002] shrm r5.y, 2, r6.y, r3.z
168[640c8416_000e3004] shrm r5.z, 4, r6.y, r3.z
169[640c8419_000e3006] shrm r6.y, 6, r6.y, r3.z
170[66888018_00186029] dp2acc.mixed.low r6.x, r10.y, r4.y, r6.x
171[640d041d_000e3004] shrm r7.y, 4, r6.z, r3.z
172[43900817_1010001b] (nop1) and.b r5.w, r6.w, c4.x
173[66888029_40186029] dp2acc.mixed.high r10.y, r10.y, r4.y, r6.x
174[c0060011_04c1c03d] ldg.a.u32 r4.y, g[r1.w+(r7.z<<2)], 4
175[640d941e_000e3002] (ss)shrm r7.z, 2, r6.w, r3.z
176[43900818_1010001c] (nop1) and.b r6.x, r7.x, c4.x
177[668a8829_0029e02a] (nop3) dp2acc.mixed.low r10.y, r10.z, r5.y, r10.y
178[668a802a_4029602a] dp2acc.mixed.high r10.z, r10.z, r5.y, r10.y
179[640d8429_000e3004] shrm r10.y, 4, r6.w, r3.z
180[640d8c1b_000e3006] (nop1) shrm r6.w, 6, r6.w, r3.z
181[668b082a_002ae02b] (nop3) dp2acc.mixed.low r10.z, r10.w, r5.z, r10.z
182[668b002b_402a602b] dp2acc.mixed.high r10.w, r10.w, r5.z, r10.z
183[43900016_1010001a] and.b r5.z, r6.z, c4.x
184[640e0c2a_000e3002] (nop1) shrm r10.z, 2, r7.x, r3.z
185[668c882b_002be02c] (nop3) dp2acc.mixed.low r10.w, r11.x, r6.y, r10.w
186[668c802c_402b602c] dp2acc.mixed.high r11.x, r11.x, r6.y, r10.w
187[640d0419_000e3002] shrm r6.y, 2, r6.z, r3.z
188[640d041a_000e3006] shrm r6.z, 6, r6.z, r3.z
189[640e042b_000e3004] shrm r10.w, 4, r7.x, r3.z
190[640e041c_000e3006] shrm r7.x, 6, r7.x, r3.z
191[768b082c_002ce011] (sy)(nop3) dp2acc.mixed.low r11.x, r4.y, r5.z, r11.x
192[668b0811_402ce011] (nop3) dp2acc.mixed.high r4.y, r4.y, r5.z, r11.x
193[668c8811_0011e012] (nop3) dp2acc.mixed.low r4.y, r4.z, r6.y, r4.y
194[668c8812_4011e012] (nop3) dp2acc.mixed.high r4.z, r4.z, r6.y, r4.y
195[668e8812_0012e013] (nop3) dp2acc.mixed.low r4.z, r4.w, r7.y, r4.z
196[668e8013_40126013] dp2acc.mixed.high r4.w, r4.w, r7.y, r4.z
197[c006000f_04c1c03f] ldg.a.u32 r3.w, g[r1.w+(r7.w<<2)], 4
198[00000200_00000000] (rpt2)nop
199[668d0813_0013e014] (nop3) dp2acc.mixed.low r4.w, r5.x, r6.z, r4.w
200[668d0814_4013e014] (nop3) dp2acc.mixed.high r5.x, r5.x, r6.z, r4.w
201[768b8814_0014e00f] (sy)(nop3) dp2acc.mixed.low r5.x, r3.w, r5.w, r5.x
202[668b800f_4014600f] dp2acc.mixed.high r3.w, r3.w, r5.w, r5.x
203[c0060013_04c1c041] ldg.a.u32 r4.w, g[r1.w+(r8.x<<2)], 4
204[00000200_00000000] (rpt2)nop
205[668f080f_000fe010] (nop3) dp2acc.mixed.low r3.w, r4.x, r7.z, r3.w
206[668f0810_400fe010] (nop3) dp2acc.mixed.high r4.x, r4.x, r7.z, r3.w
207[66948810_0010e011] (nop3) dp2acc.mixed.low r4.x, r4.y, r10.y, r4.x
208[66948811_4010e011] (nop3) dp2acc.mixed.high r4.y, r4.y, r10.y, r4.x
209[668d8811_0011e012] (nop3) dp2acc.mixed.low r4.y, r4.z, r6.w, r4.y
210[668d8812_4011e012] (nop3) dp2acc.mixed.high r4.z, r4.z, r6.w, r4.y
211[768c0812_0012e013] (sy)(nop3) dp2acc.mixed.low r4.z, r4.w, r6.x, r4.z
212[668c0013_40126013] dp2acc.mixed.high r4.w, r4.w, r6.x, r4.z
213[c0060017_04c2c003] ldg.a.u32 r5.w, g[r2.w+(r0.y<<2)], 4
214[00000200_00000000] (rpt2)nop
215[66950813_0013e014] (nop3) dp2acc.mixed.low r4.w, r5.x, r10.z, r4.w
216[66950814_4013e014] (nop3) dp2acc.mixed.high r5.x, r5.x, r10.z, r4.w
217[66958814_0014e015] (nop3) dp2acc.mixed.low r5.x, r5.y, r10.w, r5.x
218[66958815_4014e015] (nop3) dp2acc.mixed.high r5.y, r5.y, r10.w, r5.x
219[668e0815_0015e016] (nop3) dp2acc.mixed.low r5.y, r5.z, r7.x, r5.y
220[668e0016_40156016] dp2acc.mixed.high r5.z, r5.z, r7.x, r5.y
221[c006001b_04c1c043] ldg.a.u32 r6.w, g[r1.w+(r8.y<<2)], 4
222[c006000f_04c1c045] ldg.a.u32 r3.w, g[r1.w+(r8.z<<2)], 4
223[53900029_10100017] (sy)and.b r10.y, r5.w, c4.x
224[640b842d_000e3002] shrm r11.y, 2, r5.w, r3.z
225[640b842f_000e3004] shrm r11.w, 4, r5.w, r3.z
226[640b8417_000e3006] shrm r5.w, 6, r5.w, r3.z
227[66948016_0016601b] dp2acc.mixed.low r5.z, r6.w, r10.y, r5.z
228[4390002a_10100018] and.b r10.z, r6.x, c4.x
229[640c0413_000e3002] shrm r4.w, 2, r6.x, r3.z
230[640c0414_000e3004] shrm r5.x, 4, r6.x, r3.z
231[6694801b_4016601b] dp2acc.mixed.high r6.w, r6.w, r10.y, r5.z
232[640c0418_000e3006] shrm r6.x, 6, r6.x, r3.z
233[4390002b_10100019] and.b r10.w, r6.y, c4.x
234[640c8415_000e3002] shrm r5.y, 2, r6.y, r3.z
235[6696801b_001b601c] dp2acc.mixed.low r6.w, r7.x, r11.y, r6.w
236[640c8416_000e3004] shrm r5.z, 4, r6.y, r3.z
237[640c8419_000e3006] shrm r6.y, 6, r6.y, r3.z
238[4390002c_1010001a] and.b r11.x, r6.z, c4.x
239[6696801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r11.y, r6.w
240[640d041b_000eb004] (nop2) shrm r6.w, 4, r6.z, r3.z
241[6697881c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r11.w, r7.x
242[6697881d_401ce01d] (nop3) dp2acc.mixed.high r7.y, r7.y, r11.w, r7.x
243[668b881d_001de01e] (nop3) dp2acc.mixed.low r7.y, r7.z, r5.w, r7.y
244[668b801e_401d601e] dp2acc.mixed.high r7.z, r7.z, r5.w, r7.y
245[640d0417_000e3002] shrm r5.w, 2, r6.z, r3.z
246[640d0c1a_000e3006] (nop1) shrm r6.z, 6, r6.z, r3.z
247[6695081e_001ee00f] (nop3) dp2acc.mixed.low r7.z, r3.w, r10.z, r7.z
248[6695000f_401e600f] dp2acc.mixed.high r3.w, r3.w, r10.z, r7.z
249[c006001c_04c1c047] ldg.a.u32 r7.x, g[r1.w+(r8.w<<2)], 4
250[00001000_00000000] (ss)nop
251[c0060020_04c1c049] ldg.a.u32 r8.x, g[r1.w+(r9.x<<2)], 4
252[00000100_00000000] (rpt1)nop
253[6689880f_000fe010] (nop3) dp2acc.mixed.low r3.w, r4.x, r4.w, r3.w
254[66898810_400fe010] (nop3) dp2acc.mixed.high r4.x, r4.x, r4.w, r3.w
255[668a0810_0010e011] (nop3) dp2acc.mixed.low r4.x, r4.y, r5.x, r4.x
256[668a0811_4010e011] (nop3) dp2acc.mixed.high r4.y, r4.y, r5.x, r4.x
257[668c0811_0011e012] (nop3) dp2acc.mixed.low r4.y, r4.z, r6.x, r4.y
258[668c0812_4011e012] (nop3) dp2acc.mixed.high r4.z, r4.z, r6.x, r4.y
259[76958812_0012e01c] (sy)(nop3) dp2acc.mixed.low r4.z, r7.x, r10.w, r4.z
260[6695881c_4012e01c] (nop3) dp2acc.mixed.high r7.x, r7.x, r10.w, r4.z
261[668a881c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r5.y, r7.x
262[668a881d_401ce01d] (nop3) dp2acc.mixed.high r7.y, r7.y, r5.y, r7.x
263[668b081d_001de01e] (nop3) dp2acc.mixed.low r7.y, r7.z, r5.z, r7.y
264[668b081e_401de01e] (nop3) dp2acc.mixed.high r7.z, r7.z, r5.z, r7.y
265[668c881e_001ee01f] (nop3) dp2acc.mixed.low r7.z, r7.w, r6.y, r7.z
266[668c881f_401ee01f] (nop3) dp2acc.mixed.high r7.w, r7.w, r6.y, r7.z
267[6696081f_001fe020] (nop3) dp2acc.mixed.low r7.w, r8.x, r11.x, r7.w
268[66960020_401f6020] dp2acc.mixed.high r8.x, r8.x, r11.x, r7.w
269[c0060029_04c2c00d] ldg.a.u32 r10.y, g[r2.w+(r1.z<<2)], 4
270[00001000_00000000] (ss)nop
271[c0060009_04c1c04b] ldg.a.u32 r2.y, g[r1.w+(r9.y<<2)], 4
272[00000100_00000000] (rpt1)nop
273[668b8820_0020e021] (nop3) dp2acc.mixed.low r8.x, r8.y, r5.w, r8.x
274[668b8021_40206021] dp2acc.mixed.high r8.y, r8.y, r5.w, r8.x
275[c0060015_04c1c04d] ldg.a.u32 r5.y, g[r1.w+(r9.z<<2)], 4
276[00000200_00000000] (rpt2)nop
277[668d8821_0021e022] (nop3) dp2acc.mixed.low r8.y, r8.z, r6.w, r8.y
278[668d8822_4021e022] (nop3) dp2acc.mixed.high r8.z, r8.z, r6.w, r8.y
279[668d0822_0022e023] (nop3) dp2acc.mixed.low r8.z, r8.w, r6.z, r8.z
280[668d0023_40226023] dp2acc.mixed.high r8.w, r8.w, r6.z, r8.z
281[c006001f_04c1c04f] ldg.a.u32 r7.w, g[r1.w+(r9.w<<2)], 4
282[5390000f_10100029] (sy)and.b r3.w, r10.y, c4.x
283[200cc002_00000009] mov.u32u32 r0.z, r2.y
284[64148413_000e3002] shrm r4.w, 2, r10.y, r3.z
285[64148414_000e3004] shrm r5.x, 4, r10.y, r3.z
286[64148429_000e3006] shrm r10.y, 6, r10.y, r3.z
287[66878023_00236002] dp2acc.mixed.low r8.w, r0.z, r3.w, r8.w
288[200cc002_00000009] mov.u32u32 r0.z, r2.y
289[43900010_1010002a] and.b r4.x, r10.z, c4.x
290[64150419_000e3002] shrm r6.y, 2, r10.z, r3.z
291[6415041a_000e3004] shrm r6.z, 4, r10.z, r3.z
292[66878009_40236002] dp2acc.mixed.high r2.y, r0.z, r3.w, r8.w
293[c0060023_04c1c051] ldg.a.u32 r8.w, g[r1.w+(r10.x<<2)], 4
294[6415042a_000e3006] shrm r10.z, 6, r10.z, r3.z
295[43900011_1010002b] and.b r4.y, r10.w, c4.x
296[6415841b_000e3002] shrm r6.w, 2, r10.w, r3.z
297[66898009_0009600a] dp2acc.mixed.low r2.y, r2.z, r4.w, r2.y
298[6415841c_000e3004] shrm r7.x, 4, r10.w, r3.z
299[6415842b_000e3006] shrm r10.w, 6, r10.w, r3.z
300[43900012_1010002c] and.b r4.z, r11.x, c4.x
301[6689800a_4009600a] dp2acc.mixed.high r2.z, r2.z, r4.w, r2.y
302[6416041d_000e3002] shrm r7.y, 2, r11.x, r3.z
303[6416041e_000e3004] shrm r7.z, 4, r11.x, r3.z
304[6416042c_000e3006] shrm r11.x, 6, r11.x, r3.z
305[668a080a_000ae00b] (nop3) dp2acc.mixed.low r2.z, r2.w, r5.x, r2.z
306[668a080b_400ae00b] (nop3) dp2acc.mixed.high r2.w, r2.w, r5.x, r2.z
307[6694880b_000be00c] (nop3) dp2acc.mixed.low r2.w, r3.x, r10.y, r2.w
308[6694880c_400be00c] (nop3) dp2acc.mixed.high r3.x, r3.x, r10.y, r2.w
309[6688080c_000ce015] (nop3) dp2acc.mixed.low r3.x, r5.y, r4.x, r3.x
310[66880815_400ce015] (nop3) dp2acc.mixed.high r5.y, r5.y, r4.x, r3.x
311[668c8815_0015e016] (nop3) dp2acc.mixed.low r5.y, r5.z, r6.y, r5.y
312[668c8816_4015e016] (nop3) dp2acc.mixed.high r5.z, r5.z, r6.y, r5.y
313[668d0816_0016e017] (nop3) dp2acc.mixed.low r5.z, r5.w, r6.z, r5.z
314[668d0817_4016e017] (nop3) dp2acc.mixed.high r5.w, r5.w, r6.z, r5.z
315[66950817_0017e018] (nop3) dp2acc.mixed.low r5.w, r6.x, r10.z, r5.w
316[66950818_4017e018] (nop3) dp2acc.mixed.high r6.x, r6.x, r10.z, r5.w
317[66888818_0018e01f] (nop3) dp2acc.mixed.low r6.x, r7.w, r4.y, r6.x
318[6688881f_4018e01f] (nop3) dp2acc.mixed.high r7.w, r7.w, r4.y, r6.x
319[668d881f_001fe020] (nop3) dp2acc.mixed.low r7.w, r8.x, r6.w, r7.w
320[668d8820_401fe020] (nop3) dp2acc.mixed.high r8.x, r8.x, r6.w, r7.w
321[668e0820_0020e021] (nop3) dp2acc.mixed.low r8.x, r8.y, r7.x, r8.x
322[668e0821_4020e021] (nop3) dp2acc.mixed.high r8.y, r8.y, r7.x, r8.x
323[66958821_0021e022] (nop3) dp2acc.mixed.low r8.y, r8.z, r10.w, r8.y
324[66958822_4021e022] (nop3) dp2acc.mixed.high r8.z, r8.z, r10.w, r8.y
325[76890822_0022e023] (sy)(nop3) dp2acc.mixed.low r8.z, r8.w, r4.z, r8.z
326[66890823_4022e023] (nop3) dp2acc.mixed.high r8.w, r8.w, r4.z, r8.z
327[668e8823_0023e024] (nop3) dp2acc.mixed.low r8.w, r9.x, r7.y, r8.w
328[668e8824_4023e024] (nop3) dp2acc.mixed.high r9.x, r9.x, r7.y, r8.w
329[668f0824_0024e025] (nop3) dp2acc.mixed.low r9.x, r9.y, r7.z, r9.x
330[668f0825_4024e025] (nop3) dp2acc.mixed.high r9.y, r9.y, r7.z, r9.x
331[66960825_0025e026] (nop3) dp2acc.mixed.low r9.y, r9.z, r11.x, r9.y
332[66960826_4025e026] (nop3) dp2acc.mixed.high r9.z, r9.z, r11.x, r9.y
333[42580826_00d70026] (nop3) sub.u r9.z, r9.z, r53.w
334[20144026_00000026] cov.s32f32 r9.z, r9.z
335[00000200_00000000] (rpt2)nop
336[63970005_00050026] mad.f32 r1.y, r9.z, r11.z, r1.y
337[01000000_fffffeb9] jump #l10
338[202cc027_00000006] l338:
338[202cc027_00000006] mov.u32u32 r9.w, c1.z
339[202cc028_00000007] mov.u32u32 r10.x, c1.w
340[00000500_00000000] (rpt5)nop
341[c0d64f00_0180000a] stg.a.u32 g[r9.w+(r0.x<<2)], r1.y, 1
342[0b000000_00000000] l342:
342[0b000000_00000000] (jp)end
343[00000000_00000000] nop
344[00000000_00000000] nop
345[00000000_00000000] nop
346[00000000_00000000] nop
347[00000000_00000000] nop
348[00000000_00000000] nop
349[00000000_00000000] nop
350[00000000_00000000] nop
351[00000000_00000000] nop
