  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[46f000c3_2002100b] shr.b r48.w, c2.w, 2
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[20244003_0000000a] mov.f32f32 r0.w, c2.z
  8[204cc004_00000000] mov.u32u32 r1.x, 0
  9[42181800_000000c0] (ss)(nop3) add.u r0.x, r48.x, r0.x
 10[46d80805_20020000] (nop3) shl.b r1.y, r0.x, 2
 11[429808f9_100c0005] (nop3) cmps.u.lt p0.y, r1.y, c3.x
 12[00000200_00000000] (rpt2)nop
 13[00b00000_000000ce] br !p0.y, #l219
 14[42100000_00001010] add.u r0.x, c4.x, r0.x
 15[204cc006_00000000] mov.u32u32 r1.z, 0
 16[204cc00a_00000000] mov.u32u32 r2.z, 0
 17[204cc009_00000000] mov.u32u32 r2.y, 0
 18[204cc008_00000000] mov.u32u32 r2.x, 0
 19[204cc007_00000000] mov.u32u32 r1.w, 0
 20[200cc0c4_00000006] l20:
 20[200cc0c4_00000006] mov.u32u32 r49.x, r1.z
 21[429350ca_100a00c4] (ss)cmps.u.ge hr50.z, r49.x, c2.z
 22[42ad18f9_200000ca] (ss)(nop3) cmps.s.ne p0.y, hr50.z, h(0)
 23[00000200_00000000] (rpt2)nop
 24[00a00000_000000a3] br p0.y, #l187
 25[46d000c4_200300c4] shl.b r49.x, r49.x, 3
 26[4650000b_100a0000] mull.u r2.w, r0.x, c2.z
 27[202cc00c_00000006] mov.u32u32 r3.x, c1.z
 28[6181800b_000b0000] madsh.m16 r2.w, r0.x, r0.w, r2.w
 29[202cc00d_00000007] mov.u32u32 r3.y, c1.w
 30[6180000b_000b100a] madsh.m16 r2.w, c2.z, r0.x, r2.w
 31[202cc012_00000004] mov.u32u32 r4.z, c1.x
 32[202cc013_00000005] mov.u32u32 r4.w, c1.y
 33[202cc014_00000000] mov.u32u32 r5.x, c0.x
 34[202cc015_00000001] mov.u32u32 r5.y, c0.y
 35[42101018_200400c4] (ss)add.u r6.x, r49.x, 4
 36[c006000e_04c3300d] ldg.a.u32 r3.z, g[r3.x+(r1.z<<5)], 4
 37[4210000b_0006000b] add.u r2.w, r2.w, r1.z
 38[202cc016_00000002] mov.u32u32 r5.z, c0.z
 39[202cc017_00000003] mov.u32u32 r5.w, c0.w
 40[4210001b_20010006] add.u r6.w, r1.z, 1
 41[46d0001a_2004000b] shl.b r6.z, r2.w, 4
 42[204cc019_0f0f0f0f] mov.u32u32 r6.y, 0xf0f0f0f
 43[c006001f_04c30031] ldg.a.u32 r7.w, g[r3.x+(r6.x<<2)], 4
 44[c0060001_02c4900d] ldg.a.u32 r0.y, g[r4.z+(r1.z<<3)], 2
 45[00001000_00000000] (ss)nop
 46[c0060012_04c52017] ldg.a.u32 r4.z, g[r5.x+(r2.w<<4)], 4
 47[00000000_00000000] nop
 48[4210001c_2004001a] add.u r7.x, r6.z, 4
 49[4210001d_2008001a] add.u r7.y, r6.z, 8
 50[4210001e_200c001a] add.u r7.z, r6.z, 12
 51[50700012_00010012] (sy)mul.f r4.z, r4.z, r0.y
 52[200cc0c6_00000002] mov.u32u32 r49.z, r0.z
 53[40700a13_00010013] (rpt2)mul.f r4.w, (r)r4.w, r0.y
 54[200cc001_0000000a] mov.u32u32 r0.y, r2.z
 55[c006000a_04c58035] ldg.a.u32 r2.z, g[r5.z+(r6.z<<2)], 4
 56[200cc023_0000000e] mov.u32u32 r8.w, r3.z
 57[46d010c6_200300c6] (ss)shl.b r49.z, r49.z, 3
 58[53900018_1020000a] (sy)and.b r6.x, r2.z, c8.x
 59[4390001a_1020000b] and.b r6.z, r2.w, c8.x
 60[43900002_1020000c] and.b r0.z, r3.x, c8.x
 61[43900006_1020000d] and.b r1.z, r3.y, c8.x
 62[668c0023_00046023] dp2acc.mixed.low r8.w, r8.w, r6.x, r1.x
 63[6405060a_0019b004] (rpt2)shrm r2.z, 4, (r)r2.z, r6.y
 64[668c0018_4023600e] dp2acc.mixed.high r6.x, r3.z, r6.x, r8.w
 65[200cc023_00000010] mov.u32u32 r8.w, r4.x
 66[64068c0d_00193004] (nop1) shrm r3.y, 4, r3.y, r6.y
 67[668d0818_0018e00f] (nop3) dp2acc.mixed.low r6.x, r3.w, r6.z, r6.x
 68[668d081a_4018e00f] (nop3) dp2acc.mixed.high r6.z, r3.w, r6.z, r6.x
 69[6681001a_001a6023] dp2acc.mixed.low r6.z, r8.w, r0.z, r6.z
 70[200cc023_00000010] mov.u32u32 r8.w, r4.x
 71[00000200_00000000] (rpt2)nop
 72[66810002_401a6023] dp2acc.mixed.high r0.z, r8.w, r0.z, r6.z
 73[200cc023_0000000e] mov.u32u32 r8.w, r3.z
 74[00000100_00000000] (rpt1)nop
 75[66830802_0002e011] (nop3) dp2acc.mixed.low r0.z, r4.y, r1.z, r0.z
 76[66830806_4002e011] (nop3) dp2acc.mixed.high r1.z, r4.y, r1.z, r0.z
 77[66850806_0006e01f] (nop3) dp2acc.mixed.low r1.z, r7.w, r2.z, r1.z
 78[6685000a_4006601f] dp2acc.mixed.high r2.z, r7.w, r2.z, r1.z
 79[200cc006_0000001b] mov.u32u32 r1.z, r6.w
 80[00000100_00000000] (rpt1)nop
 81[6685880a_000ae020] (nop3) dp2acc.mixed.low r2.z, r8.x, r2.w, r2.z
 82[6685880b_400ae020] (nop3) dp2acc.mixed.high r2.w, r8.x, r2.w, r2.z
 83[6686080b_000be021] (nop3) dp2acc.mixed.low r2.w, r8.y, r3.x, r2.w
 84[6686080c_400be021] (nop3) dp2acc.mixed.high r3.x, r8.y, r3.x, r2.w
 85[6686880c_000ce022] (nop3) dp2acc.mixed.low r3.x, r8.z, r3.y, r3.x
 86[6686880d_400ce022] (nop3) dp2acc.mixed.high r3.y, r8.z, r3.y, r3.x
 87[4258180d_00c6000d] (ss)(nop3) sub.u r3.y, r3.y, r49.z
 88[2014400d_0000000d] cov.s32f32 r3.y, r3.y
 89[00000200_00000000] (rpt2)nop
 90[6389080a_0001800d] (nop3) mad.f32 r2.z, r3.y, r4.z, r0.y
 91[200cc001_0000000a] mov.u32u32 r0.y, r2.z
 92[c006000a_04c58039] ldg.a.u32 r2.z, g[r5.z+(r7.x<<2)], 4
 93[53900012_1020000a] (sy)and.b r4.z, r2.z, c8.x
 94[43900018_1020000b] and.b r6.x, r2.w, c8.x
 95[4390001c_1020000c] and.b r7.x, r3.x, c8.x
 96[6405040a_00193004] shrm r2.z, 4, r2.z, r6.y
 97[6689001a_00046023] dp2acc.mixed.low r6.z, r8.w, r4.z, r1.x
 98[200cc023_0000000e] mov.u32u32 r8.w, r3.z
 99[6405850b_0019b004] (rpt1)shrm r2.w, 4, (r)r2.w, r6.y
100[00000000_00000000] nop
101[66890012_401a6023] dp2acc.mixed.high r4.z, r8.w, r4.z, r6.z
102[200cc023_00000010] mov.u32u32 r8.w, r4.x
103[00000100_00000000] (rpt1)nop
104[668c0812_0012e00f] (nop3) dp2acc.mixed.low r4.z, r3.w, r6.x, r4.z
105[668c0818_4012e00f] (nop3) dp2acc.mixed.high r6.x, r3.w, r6.x, r4.z
106[668e0018_00186023] dp2acc.mixed.low r6.x, r8.w, r7.x, r6.x
107[200cc023_00000010] mov.u32u32 r8.w, r4.x
108[00000200_00000000] (rpt2)nop
109[668e001c_40186023] dp2acc.mixed.high r7.x, r8.w, r7.x, r6.x
110[43900023_1020000d] and.b r8.w, r3.y, c8.x
111[6406840d_0019b004] (nop2) shrm r3.y, 4, r3.y, r6.y
112[6691881c_001ce011] (nop3) dp2acc.mixed.low r7.x, r4.y, r8.w, r7.x
113[66918823_401ce011] (nop3) dp2acc.mixed.high r8.w, r4.y, r8.w, r7.x
114[66850823_0023e01f] (nop3) dp2acc.mixed.low r8.w, r7.w, r2.z, r8.w
115[6685080a_4023e01f] (nop3) dp2acc.mixed.high r2.z, r7.w, r2.z, r8.w
116[6685880a_000ae020] (nop3) dp2acc.mixed.low r2.z, r8.x, r2.w, r2.z
117[6685880b_400ae020] (nop3) dp2acc.mixed.high r2.w, r8.x, r2.w, r2.z
118[6686080b_000be021] (nop3) dp2acc.mixed.low r2.w, r8.y, r3.x, r2.w
119[6686080c_400be021] (nop3) dp2acc.mixed.high r3.x, r8.y, r3.x, r2.w
120[6686880c_000ce022] (nop3) dp2acc.mixed.low r3.x, r8.z, r3.y, r3.x
121[6686880d_400ce022] (nop3) dp2acc.mixed.high r3.y, r8.z, r3.y, r3.x
122[4258080d_00c6000d] (nop3) sub.u r3.y, r3.y, r49.z
123[2014400d_0000000d] cov.s32f32 r3.y, r3.y
124[00000200_00000000] (rpt2)nop
125[63898009_0009000d] mad.f32 r2.y, r3.y, r4.w, r2.y
126[c006000a_04c5803b] ldg.a.u32 r2.z, g[r5.z+(r7.y<<2)], 4
127[200cd01d_0000000e] (ss)mov.u32u32 r7.y, r3.z
128[53900912_1020000a] (sy)(rpt1)and.b r4.z, (r)r2.z, c8.x
129[4390001a_1020000c] and.b r6.z, r3.x, c8.x
130[4390001c_1020000d] and.b r7.x, r3.y, c8.x
131[66890018_0004601d] dp2acc.mixed.low r6.x, r7.y, r4.z, r1.x
132[200cc01d_0000000e] mov.u32u32 r7.y, r3.z
133[6405060a_0019b004] (rpt2)shrm r2.z, 4, (r)r2.z, r6.y
134[66890012_4018601d] dp2acc.mixed.high r4.z, r7.y, r4.z, r6.x
135[6406840d_0019b004] (nop2) shrm r3.y, 4, r3.y, r6.y
136[66898812_0012e00f] (nop3) dp2acc.mixed.low r4.z, r3.w, r4.w, r4.z
137[66898813_4012e00f] (nop3) dp2acc.mixed.high r4.w, r3.w, r4.w, r4.z
138[668d0813_0013e010] (nop3) dp2acc.mixed.low r4.w, r4.x, r6.z, r4.w
139[668d081a_4013e010] (nop3) dp2acc.mixed.high r6.z, r4.x, r6.z, r4.w
140[668e081a_001ae011] (nop3) dp2acc.mixed.low r6.z, r4.y, r7.x, r6.z
141[668e081c_401ae011] (nop3) dp2acc.mixed.high r7.x, r4.y, r7.x, r6.z
142[6685081c_001ce01f] (nop3) dp2acc.mixed.low r7.x, r7.w, r2.z, r7.x
143[6685080a_401ce01f] (nop3) dp2acc.mixed.high r2.z, r7.w, r2.z, r7.x
144[6685880a_000ae020] (nop3) dp2acc.mixed.low r2.z, r8.x, r2.w, r2.z
145[6685880b_400ae020] (nop3) dp2acc.mixed.high r2.w, r8.x, r2.w, r2.z
146[6686080b_000be021] (nop3) dp2acc.mixed.low r2.w, r8.y, r3.x, r2.w
147[6686080c_400be021] (nop3) dp2acc.mixed.high r3.x, r8.y, r3.x, r2.w
148[6686880c_000ce022] (nop3) dp2acc.mixed.low r3.x, r8.z, r3.y, r3.x
149[6686880d_400ce022] (nop3) dp2acc.mixed.high r3.y, r8.z, r3.y, r3.x
150[4258080d_00c6000d] (nop3) sub.u r3.y, r3.y, r49.z
151[2014400d_0000000d] cov.s32f32 r3.y, r3.y
152[00000200_00000000] (rpt2)nop
153[638a0008_0008000d] mad.f32 r2.x, r3.y, r5.x, r2.x
154[c006000a_04c5803d] ldg.a.u32 r2.z, g[r5.z+(r7.z<<2)], 4
155[200cd017_0000000e] (ss)mov.u32u32 r5.w, r3.z
156[53900912_1020000a] (sy)(rpt1)and.b r4.z, (r)r2.z, c8.x
157[6405050a_0019b004] (rpt1)shrm r2.z, 4, (r)r2.z, r6.y
158[66890014_00046017] dp2acc.mixed.low r5.x, r5.w, r4.z, r1.x
159[200cc017_0000000e] mov.u32u32 r5.w, r3.z
160[00000200_00000000] (rpt2)nop
161[6689000e_40146017] dp2acc.mixed.high r3.z, r5.w, r4.z, r5.x
162[43900014_1020000c] and.b r5.x, r3.x, c8.x
163[6406040c_00193004] shrm r3.x, 4, r3.x, r6.y
164[64068419_00193004] shrm r6.y, 4, r3.y, r6.y
165[6689800e_000e600f] dp2acc.mixed.low r3.z, r3.w, r4.w, r3.z
166[4398000d_1020000d] (nop2) and.b r3.y, r3.y, c8.x
167[6689880f_400ee00f] (nop3) dp2acc.mixed.high r3.w, r3.w, r4.w, r3.z
168[668a080f_000fe010] (nop3) dp2acc.mixed.low r3.w, r4.x, r5.x, r3.w
169[668a0810_400fe010] (nop3) dp2acc.mixed.high r4.x, r4.x, r5.x, r3.w
170[66868810_0010e011] (nop3) dp2acc.mixed.low r4.x, r4.y, r3.y, r4.x
171[66868811_4010e011] (nop3) dp2acc.mixed.high r4.y, r4.y, r3.y, r4.x
172[66850811_0011e01f] (nop3) dp2acc.mixed.low r4.y, r7.w, r2.z, r4.y
173[6685001f_4011601f] dp2acc.mixed.high r7.w, r7.w, r2.z, r4.y
174[200cc00a_00000001] mov.u32u32 r2.z, r0.y
175[00000100_00000000] (rpt1)nop
176[6685881f_001fe020] (nop3) dp2acc.mixed.low r7.w, r8.x, r2.w, r7.w
177[66858820_401fe020] (nop3) dp2acc.mixed.high r8.x, r8.x, r2.w, r7.w
178[66860820_0020e021] (nop3) dp2acc.mixed.low r8.x, r8.y, r3.x, r8.x
179[66860821_4020e021] (nop3) dp2acc.mixed.high r8.y, r8.y, r3.x, r8.x
180[668c8821_0021e022] (nop3) dp2acc.mixed.low r8.y, r8.z, r6.y, r8.y
181[668c8822_4021e022] (nop3) dp2acc.mixed.high r8.z, r8.z, r6.y, r8.y
182[42580822_00c60022] (nop3) sub.u r8.z, r8.z, r49.z
183[20144022_00000022] cov.s32f32 r8.z, r8.z
184[00000200_00000000] (rpt2)nop
185[638a8007_00070022] mad.f32 r1.w, r8.z, r5.y, r1.w
186[01000000_ffffff5a] jump #l20
187[202cc015_00000008] l187:
187[202cc015_00000008] mov.u32u32 r5.y, c2.x
188[202cc016_00000009] mov.u32u32 r5.z, c2.y
189[42100017_20010005] add.u r5.w, r1.y, 1
190[42100018_20020005] add.u r6.x, r1.y, 2
191[42100805_20030005] (nop1) add.u r1.y, r1.y, 3
192[429008f8_100c0017] (nop1) cmps.u.lt p0.x, r5.w, c3.x
193[c0d62b00_01802014] stg.a.u32 g[r5.y+(r0.x<<4)], r2.z, 1
194[00000400_00000000] (rpt4)nop
195[06820000_00000000] predt
196[202cc019_00000008] mov.u32u32 r6.y, c2.x
197[202cc01a_00000009] mov.u32u32 r6.z, c2.y
198[00000500_00000000] (rpt5)nop
199[c0d63300_01802212] stg.a.u32 g[r6.y+(((r0.x<<2)+1)<<2)], r2.y, 1
200[07820000_00000000] prede
201[00000600_00000000] (rpt6)nop
202[429808f8_100c0018] (nop3) cmps.u.lt p0.x, r6.x, c3.x
203[00000200_00000000] (rpt2)nop
204[06820000_00000000] predt
205[202cc01b_00000008] mov.u32u32 r6.w, c2.x
206[202cc01c_00000009] mov.u32u32 r7.x, c2.y
207[00000500_00000000] (rpt5)nop
208[c0d63700_01802410] stg.a.u32 g[r6.w+(((r0.x<<2)+2)<<2)], r2.x, 1
209[07820000_00000000] prede
210[00000600_00000000] (rpt6)nop
211[429808f8_100c0005] (nop3) cmps.u.lt p0.x, r1.y, c3.x
212[00000200_00000000] (rpt2)nop
213[06820000_00000000] predt
214[202cc01d_00000008] mov.u32u32 r7.y, c2.x
215[202cc01e_00000009] mov.u32u32 r7.z, c2.y
216[00000500_00000000] (rpt5)nop
217[c0d63b00_0180260e] stg.a.u32 g[r7.y+(((r0.x<<2)+3)<<2)], r1.w, 1
218[07820000_00000000] prede
219[08000600_00000000] l219:
219[08000600_00000000] (jp)(rpt6)nop
220[03000000_00000000] end
221[00000000_00000000] nop
222[00000000_00000000] nop
223[00000000_00000000] nop
224[00000000_00000000] nop
225[00000000_00000000] nop
226[00000000_00000000] nop
227[00000000_00000000] nop
228[00000000_00000000] nop
229[00000000_00000000] nop
230[00000000_00000000] nop
231[00000000_00000000] nop
232[00000000_00000000] nop
233[00000000_00000000] nop
234[00000000_00000000] nop
235[00000000_00000000] nop
236[00000000_00000000] nop
237[00000000_00000000] nop
238[00000000_00000000] nop
239[00000000_00000000] nop
