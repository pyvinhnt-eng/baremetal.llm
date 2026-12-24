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
 15[00a00020_00000116] brao p0.y, p0.x, #l293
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
 29[00800000_000000c5] br p0.x, #l226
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
 54[46f000c3_201000c9] shr.b r48.w, r50.y, 16
 55[465000d4_00d100c9] mull.u r53.x, r50.y, r52.y
 56[465000cd_00c3100a] mull.u r51.y, c2.z, r48.w
 57[46d000d7_201000d4] shl.b r53.w, r53.x, 16
 58[46d000d0_201000cd] shl.b r52.x, r51.y, 16
 59[421000dd_00da00d7] add.u r55.y, r53.w, r54.z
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
 75[200cd01b_000000cf] (ss)mov.u32u32 r6.w, r51.w
 76[46d000cf_200300cf] shl.b r51.w, r51.w, 3
 77[42100009_00cb0009] add.u r2.y, r2.y, r50.w
 78[202cc013_00000004] mov.u32u32 r4.w, c1.x
 79[202cc014_00000005] mov.u32u32 r5.x, c1.y
 80[202cc015_00000000] mov.u32u32 r5.y, c0.x
 81[46d0000c_20030009] shl.b r3.x, r2.y, 3
 82[200cc001_00000009] mov.u32u32 r0.y, r2.y
 83[4210101c_200400cf] (ss)add.u r7.x, r51.w, 4
 84[c006000d_04c2b013] ldg.a.u32 r3.y, g[r2.z+(r2.y<<5)], 4
 85[46d000cf_201000cc] shl.b r51.w, r51.x, 16
 86[421000d2_00dc00cf] add.u r52.z, r51.w, r55.x
 87[421000d5_00cb00d2] add.u r53.y, r52.z, r50.w
 88[46d000d8_200300d5] shl.b r54.x, r53.y, 3
 89[421000cb_200100cb] add.u r50.w, r50.w, 1
 90[202cc016_00000001] mov.u32u32 r5.z, c0.y
 91[4218080c_2004000c] (nop3) add.u r3.x, r3.x, 4
 92[00000200_00000000] (rpt2)nop
 93[c0060017_04c28019] ldg.a.u32 r5.w, g[r2.z+(r3.x<<2)], 4
 94[00001000_00000000] (ss)nop
 95[c0060009_04c47037] ldg.a.u32 r2.y, g[r4.y+(r6.w<<5)], 4
 96[c006001c_04c44039] ldg.a.u32 r7.x, g[r4.y+(r7.x<<2)], 4
 97[76868802_0004e009] (sy)(nop3) dp2acc.mixed.low r0.z, r2.y, r3.y, r1.x
 98[66868009_40026009] dp2acc.mixed.high r2.y, r2.y, r3.y, r0.z
 99[42180002_200400d9] (nop2) add.u r0.z, r54.y, 4
100[66870809_0009e00a] (nop3) dp2acc.mixed.low r2.y, r2.z, r3.z, r2.y
101[6687080a_4009e00a] (nop3) dp2acc.mixed.high r2.z, r2.z, r3.z, r2.y
102[6687880a_000ae00b] (nop3) dp2acc.mixed.low r2.z, r2.w, r3.w, r2.z
103[6687800b_400a600b] dp2acc.mixed.high r2.w, r2.w, r3.w, r2.z
104[c0060009_02c4d037] ldg.a.u32 r2.y, g[r4.w+(r6.w<<3)], 2
105[00000200_00000000] (rpt2)nop
106[6688080b_000be00c] (nop3) dp2acc.mixed.low r2.w, r3.x, r4.x, r2.w
107[6688000c_400b600c] dp2acc.mixed.high r3.x, r3.x, r4.x, r2.w
108[c006000b_01c54003] ldg.a.u32 r2.w, g[r5.y+(r0.y<<2)], 1
109[42101001_200400d8] (ss)add.u r0.y, r54.x, 4
110[200cc015_000000d6] mov.u32u32 r5.y, r53.z
111[200cc016_000000d7] mov.u32u32 r5.z, r53.w
112[46d000d7_200300d7] shl.b r53.w, r53.w, 3
113[668b880c_000ce01c] (nop3) dp2acc.mixed.low r3.x, r7.x, r5.w, r3.x
114[668b801c_400c601c] dp2acc.mixed.high r7.x, r7.x, r5.w, r3.x
115[200cc00c_000000d5] mov.u32u32 r3.x, r53.y
116[00000100_00000000] (rpt1)nop
117[668c081c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r6.x, r7.x
118[668c081d_401ce01d] (nop3) dp2acc.mixed.high r7.y, r7.y, r6.x, r7.x
119[668c881d_001de01e] (nop3) dp2acc.mixed.low r7.y, r7.z, r6.y, r7.y
120[668c881e_401de01e] (nop3) dp2acc.mixed.high r7.z, r7.z, r6.y, r7.y
121[668d081e_001ee01f] (nop3) dp2acc.mixed.low r7.z, r7.w, r6.z, r7.z
122[668d001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r6.z, r7.z
123[c006001b_04c47019] ldg.a.u32 r6.w, g[r4.y+(r3.x<<5)], 4
124[300cc0df_0000000a] (sy)mov.u32u32 r55.w, r2.z
125[40700009_0009000b] mul.f r2.y, r2.w, r2.y
126[6686900a_0004601b] (ss)dp2acc.mixed.low r2.z, r6.w, r3.y, r1.x
127[46d808df_200700df] (nop3) shl.b r55.w, r55.w, 7
128[6686801b_400a601b] dp2acc.mixed.high r6.w, r6.w, r3.y, r2.z
129[200cc00a_0000001a] mov.u32u32 r2.z, r6.z
130[00000100_00000000] (rpt1)nop
131[6687081b_001be01c] (nop3) dp2acc.mixed.low r6.w, r7.x, r3.z, r6.w
132[6687001c_401b601c] dp2acc.mixed.high r7.x, r7.x, r3.z, r6.w
133[4258101f_00df001f] (ss)(nop2) sub.u r7.w, r7.w, r55.w
134[6687801c_001c601d] dp2acc.mixed.low r7.x, r7.y, r3.w, r7.x
135[2014401f_0000001f] cov.s32f32 r7.w, r7.w
136[00000100_00000000] (rpt1)nop
137[6687801d_401c601d] dp2acc.mixed.high r7.y, r7.y, r3.w, r7.x
138[63848008_0008001f] mad.f32 r2.x, r7.w, r2.y, r2.x
139[42100809_200400d7] (nop1) add.u r2.y, r53.w, 4
140[6688081d_001de01e] (nop3) dp2acc.mixed.low r7.y, r7.z, r4.x, r7.y
141[6688001e_401d601e] dp2acc.mixed.high r7.z, r7.z, r4.x, r7.y
142[c006001a_04c44003] ldg.a.u32 r6.z, g[r4.y+(r0.y<<2)], 4
143[00000200_00000000] (rpt2)nop
144[768b881e_001ee01a] (sy)(nop3) dp2acc.mixed.low r7.z, r6.z, r5.w, r7.z
145[668b881a_401ee01a] (nop3) dp2acc.mixed.high r6.z, r6.z, r5.w, r7.z
146[668c081a_001ae01b] (nop3) dp2acc.mixed.low r6.z, r6.w, r6.x, r6.z
147[668c081b_401ae01b] (nop3) dp2acc.mixed.high r6.w, r6.w, r6.x, r6.z
148[668c881b_001be01c] (nop3) dp2acc.mixed.low r6.w, r7.x, r6.y, r6.w
149[668c801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r6.y, r6.w
150[c006001a_02c4d019] ldg.a.u32 r6.z, g[r4.w+(r3.x<<3)], 2
151[200cd00c_00000000] (ss)mov.u32u32 r3.x, r0.x
152[00000100_00000000] (rpt1)nop
153[6685081c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r2.z, r7.x
154[6685081d_401ce01d] (nop3) dp2acc.mixed.high r7.y, r7.y, r2.z, r7.x
155[200cc001_0000001d] mov.u32u32 r0.y, r7.y
156[300cc0da_0000001b] (sy)mov.u32u32 r54.z, r6.w
157[4070001a_001a000b] mul.f r6.z, r2.w, r6.z
158[00001000_00000000] (ss)nop
159[c006001b_04c4702b] ldg.a.u32 r6.w, g[r4.y+(r5.y<<5)], 4
160[46d000da_200700da] shl.b r54.z, r54.z, 7
161[42581801_00da0001] (ss)(nop3) sub.u r0.y, r0.y, r54.z
162[20144001_00000001] cov.s32f32 r0.y, r0.y
163[00000200_00000000] (rpt2)nop
164[638d0007_00070001] mad.f32 r1.w, r0.y, r6.z, r1.w
165[200cc01a_00000003] mov.u32u32 r6.z, r0.w
166[c0060000_04c44005] ldg.a.u32 r0.x, g[r4.y+(r0.z<<2)], 4
167[7686801f_0004601b] (sy)dp2acc.mixed.low r7.w, r6.w, r3.y, r1.x
168[200cc020_0000001b] mov.u32u32 r8.x, r6.w
169[00000200_00000000] (rpt2)nop
170[6686881b_401fe020] (nop3) dp2acc.mixed.high r6.w, r8.x, r3.y, r7.w
171[6687081b_001be01c] (nop3) dp2acc.mixed.low r6.w, r7.x, r3.z, r6.w
172[6687081c_401be01c] (nop3) dp2acc.mixed.high r7.x, r7.x, r3.z, r6.w
173[6687881c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r3.w, r7.x
174[6687881d_401ce01d] (nop3) dp2acc.mixed.high r7.y, r7.y, r3.w, r7.x
175[6688081d_001de01e] (nop3) dp2acc.mixed.low r7.y, r7.z, r4.x, r7.y
176[6688081e_401de01e] (nop3) dp2acc.mixed.high r7.z, r7.z, r4.x, r7.y
177[668b881e_001ee000] (nop3) dp2acc.mixed.low r7.z, r0.x, r5.w, r7.z
178[668b8800_401ee000] (nop3) dp2acc.mixed.high r0.x, r0.x, r5.w, r7.z
179[668c0800_0000e001] (nop3) dp2acc.mixed.low r0.x, r0.y, r6.x, r0.x
180[668c0801_4000e001] (nop3) dp2acc.mixed.high r0.y, r0.y, r6.x, r0.x
181[668c8801_0001e002] (nop3) dp2acc.mixed.low r0.y, r0.z, r6.y, r0.y
182[668c8002_40016002] dp2acc.mixed.high r0.z, r0.z, r6.y, r0.y
183[c0060000_02c4d02b] ldg.a.u32 r0.x, g[r4.w+(r5.y<<3)], 2
184[c006001b_04c4702d] ldg.a.u32 r6.w, g[r4.y+(r5.z<<5)], 4
185[00000200_00000000] (rpt2)nop
186[66850802_0002e003] (nop3) dp2acc.mixed.low r0.z, r0.w, r2.z, r0.z
187[66850003_40026003] dp2acc.mixed.high r0.w, r0.w, r2.z, r0.z
188[300cc0db_00000001] (sy)mov.u32u32 r54.w, r0.y
189[40700000_0000000b] mul.f r0.x, r2.w, r0.x
190[46d018db_200700db] (ss)(nop1) shl.b r54.w, r54.w, 7
191[42581803_00db0003] (ss)(nop3) sub.u r0.w, r0.w, r54.w
192[20144003_00000003] cov.s32f32 r0.w, r0.w
193[00000200_00000000] (rpt2)nop
194[63800006_00060003] mad.f32 r1.z, r0.w, r0.x, r1.z
195[c0060000_04c44013] ldg.a.u32 r0.x, g[r4.y+(r2.y<<2)], 4
196[00001000_00000000] (ss)nop
197[c0060011_02c4d02d] ldg.a.u32 r4.y, g[r4.w+(r5.z<<3)], 2
198[66869013_0004601b] (ss)dp2acc.mixed.low r4.w, r6.w, r3.y, r1.x
199[300cc0dc_00000012] (sy)mov.u32u32 r55.x, r4.z
200[4070000b_0011000b] mul.f r2.w, r2.w, r4.y
201[200cd012_0000001b] (ss)mov.u32u32 r4.z, r6.w
202[46d808dc_200700dc] (nop3) shl.b r55.x, r55.x, 7
203[6686881b_4013e012] (nop3) dp2acc.mixed.high r6.w, r4.z, r3.y, r4.w
204[6687081b_001be01c] (nop3) dp2acc.mixed.low r6.w, r7.x, r3.z, r6.w
205[6687081c_401be01c] (nop3) dp2acc.mixed.high r7.x, r7.x, r3.z, r6.w
206[6687881c_001ce01d] (nop3) dp2acc.mixed.low r7.x, r7.y, r3.w, r7.x
207[6687881d_401ce01d] (nop3) dp2acc.mixed.high r7.y, r7.y, r3.w, r7.x
208[6688081d_001de01e] (nop3) dp2acc.mixed.low r7.y, r7.z, r4.x, r7.y
209[6688081e_401de01e] (nop3) dp2acc.mixed.high r7.z, r7.z, r4.x, r7.y
210[668b881e_001ee000] (nop3) dp2acc.mixed.low r7.z, r0.x, r5.w, r7.z
211[668b8800_401ee000] (nop3) dp2acc.mixed.high r0.x, r0.x, r5.w, r7.z
212[668c0800_0000e001] (nop3) dp2acc.mixed.low r0.x, r0.y, r6.x, r0.x
213[668c0001_40006001] dp2acc.mixed.high r0.y, r0.y, r6.x, r0.x
214[200cc000_0000000c] mov.u32u32 r0.x, r3.x
215[00000100_00000000] (rpt1)nop
216[668c8801_0001e002] (nop3) dp2acc.mixed.low r0.y, r0.z, r6.y, r0.y
217[668c8802_4001e002] (nop3) dp2acc.mixed.high r0.z, r0.z, r6.y, r0.y
218[66850802_0002e003] (nop3) dp2acc.mixed.low r0.z, r0.w, r2.z, r0.z
219[66850803_4002e003] (nop3) dp2acc.mixed.high r0.w, r0.w, r2.z, r0.z
220[42581803_00dc0003] (ss)(nop3) sub.u r0.w, r0.w, r55.x
221[20144003_00000003] cov.s32f32 r0.w, r0.w
222[00000200_00000000] (rpt2)nop
223[63858005_00050003] mad.f32 r1.y, r0.w, r2.w, r1.y
224[200cc003_0000001a] mov.u32u32 r0.w, r6.z
225[01000000_ffffff39] jump #l26
226[46f000dd_2010100e] l226:
226[46f000dd_2010100e] shr.b r55.y, c3.z, 16
227[465000de_100e00c1] mull.u r55.z, r48.y, c3.z
228[465000dd_00dd00c1] mull.u r55.y, r48.y, r55.y
229[46d000dd_201000dd] shl.b r55.y, r55.y, 16
230[46f000c1_201000c1] shr.b r48.y, r48.y, 16
231[421000dd_00de00dd] add.u r55.y, r55.y, r55.z
232[465000c1_00c1100e] mull.u r48.y, c3.z, r48.y
233[46d000c1_201000c1] shl.b r48.y, r48.y, 16
234[421000c1_00dd00c1] add.u r48.y, r48.y, r55.y
235[429049c0_100d00c5] (rpt1)cmps.u.lt hr48.x, (r)r49.y, c3.y
236[202cc014_00000008] mov.u32u32 r5.x, c2.x
237[202cc015_00000009] mov.u32u32 r5.y, c2.y
238[42101016_000000c1] (ss)add.u r5.z, r48.y, r0.x
239[429040c2_100d00c7] cmps.u.lt hr48.z, r49.w, c3.y
240[42ad08f8_200000c0] (nop3) cmps.s.ne p0.x, hr48.x, h(0)
241[00000100_00000000] (rpt1)nop
242[c0d62916_01800010] stg.a.u32 g[r5.x+(r5.z<<2)], r2.x, 1
243[00000000_00000000] nop
244[00900000_0000000f] br !p0.x, #l259
245[46f000c2_2010100e] shr.b r48.z, c3.z, 16
246[465000c3_100e00c5] mull.u r48.w, r49.y, c3.z
247[465000c2_00c200c5] mull.u r48.z, r49.y, r48.z
248[46d000c2_201000c2] shl.b r48.z, r48.z, 16
249[46f000c5_201000c5] shr.b r49.y, r49.y, 16
250[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
251[465000c5_00c5100e] mull.u r49.y, c3.z, r49.y
252[46d000c5_201000c5] shl.b r49.y, r49.y, 16
253[421000c5_00c200c5] add.u r49.y, r49.y, r48.z
254[202cc017_00000008] mov.u32u32 r5.w, c2.x
255[202cc018_00000009] mov.u32u32 r6.x, c2.y
256[42181819_000000c5] (ss)(nop3) add.u r6.y, r49.y, r0.x
257[00000200_00000000] (rpt2)nop
258[c0d62f19_0180000e] stg.a.u32 g[r5.w+(r6.y<<2)], r1.w, 1
259[42ad08f8_200000c1] l259:
259[42ad08f8_200000c1] (nop3) cmps.s.ne p0.x, hr48.y, h(0)
260[00000200_00000000] (rpt2)nop
261[00900000_0000000f] br !p0.x, #l276
262[46f000c4_2010100e] shr.b r49.x, c3.z, 16
263[465000c5_100e00c6] mull.u r49.y, r49.z, c3.z
264[465000c4_00c400c6] mull.u r49.x, r49.z, r49.x
265[46d000c4_201000c4] shl.b r49.x, r49.x, 16
266[46f000c6_201000c6] shr.b r49.z, r49.z, 16
267[421000c4_00c500c4] add.u r49.x, r49.x, r49.y
268[465000c6_00c6100e] mull.u r49.z, c3.z, r49.z
269[46d000c6_201000c6] shl.b r49.z, r49.z, 16
270[421000c6_00c400c6] add.u r49.z, r49.z, r49.x
271[202cc01a_00000008] mov.u32u32 r6.z, c2.x
272[202cc01b_00000009] mov.u32u32 r6.w, c2.y
273[4218181c_000000c6] (ss)(nop3) add.u r7.x, r49.z, r0.x
274[00000200_00000000] (rpt2)nop
275[c0d6351c_0180000c] stg.a.u32 g[r6.z+(r7.x<<2)], r1.z, 1
276[42ad18f8_200000c2] l276:
276[42ad18f8_200000c2] (ss)(nop3) cmps.s.ne p0.x, hr48.z, h(0)
277[00000200_00000000] (rpt2)nop
278[00900000_0000000f] br !p0.x, #l293
279[46f000c6_2010100e] shr.b r49.z, c3.z, 16
280[465000c8_100e00c7] mull.u r50.x, r49.w, c3.z
281[465000c6_00c600c7] mull.u r49.z, r49.w, r49.z
282[46d000c6_201000c6] shl.b r49.z, r49.z, 16
283[46f000c7_201000c7] shr.b r49.w, r49.w, 16
284[421000c6_00c800c6] add.u r49.z, r49.z, r50.x
285[465000c7_00c7100e] mull.u r49.w, c3.z, r49.w
286[46d000c7_201000c7] shl.b r49.w, r49.w, 16
287[421000c7_00c600c7] add.u r49.w, r49.w, r49.z
288[202cc01d_00000008] mov.u32u32 r7.y, c2.x
289[202cc01e_00000009] mov.u32u32 r7.z, c2.y
290[42181800_000000c7] (ss)(nop3) add.u r0.x, r49.w, r0.x
291[00000200_00000000] (rpt2)nop
292[c0d63b00_0180000a] stg.a.u32 g[r7.y+(r0.x<<2)], r1.y, 1
293[0b000000_00000000] l293:
293[0b000000_00000000] (jp)end
294[00000000_00000000] nop
295[00000000_00000000] nop
296[00000000_00000000] nop
297[00000000_00000000] nop
298[00000000_00000000] nop
299[00000000_00000000] nop
300[00000000_00000000] nop
301[00000000_00000000] nop
302[00000000_00000000] nop
303[00000000_00000000] nop
