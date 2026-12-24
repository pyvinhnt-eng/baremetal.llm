  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[46f000c3_20021009] shr.b r48.w, c2.y, 2
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[20244003_00000008] mov.f32f32 r0.w, c2.x
  8[204cc004_00000000] mov.u32u32 r1.x, 0
  9[42181800_000000c0] (ss)(nop3) add.u r0.x, r48.x, r0.x
 10[46d80805_20020000] (nop3) shl.b r1.y, r0.x, 2
 11[429808f9_100a0005] (nop3) cmps.u.lt p0.y, r1.y, c2.z
 12[00000200_00000000] (rpt2)nop
 13[00b00000_00000406] br !p0.y, #l1043
 14[204cc0c4_00000000] mov.u32u32 r49.x, 0
 15[42100000_00001010] add.u r0.x, c4.x, r0.x
 16[204cc006_00000000] mov.u32u32 r1.z, 0
 17[204cc009_00000000] mov.u32u32 r2.y, 0
 18[204cc008_00000000] mov.u32u32 r2.x, 0
 19[204cc007_00000000] mov.u32u32 r1.w, 0
 20[429340ca_100800c4] l20:
 20[429340ca_100800c4] cmps.u.ge hr50.z, r49.x, c2.x
 21[42ad18f9_200000ca] (ss)(nop3) cmps.s.ne p0.y, hr50.z, h(0)
 22[00000200_00000000] (rpt2)nop
 23[00a00000_000003dc] br p0.y, #l1011
 24[46f000c6_201000c4] shr.b r49.z, r49.x, 16
 25[465000c7_204900c4] mull.u r49.w, r49.x, 73
 26[465000c6_00c62049] mull.u r49.z, 73, r49.z
 27[46d000c6_201000c6] shl.b r49.z, r49.z, 16
 28[421000c6_00c700c6] add.u r49.z, r49.z, r49.w
 29[4650000a_10080000] mull.u r2.z, r0.x, c2.x
 30[202cc00b_00000004] mov.u32u32 r2.w, c1.x
 31[6181800a_000a0000] madsh.m16 r2.z, r0.x, r0.w, r2.z
 32[202cc00c_00000005] mov.u32u32 r3.x, c1.y
 33[6180000a_000a1008] madsh.m16 r2.z, c2.x, r0.x, r2.z
 34[202cc00d_00000000] mov.u32u32 r3.y, c0.x
 35[202cc00e_00000001] mov.u32u32 r3.z, c0.y
 36[202cc00f_00000002] mov.u32u32 r3.w, c0.z
 37[4210000a_00c4000a] add.u r2.z, r2.z, r49.x
 38[421000c4_200100c4] add.u r49.x, r49.x, 1
 39[202cc010_00000003] mov.u32u32 r4.x, c0.w
 40[204cc012_03030303] mov.u32u32 r4.z, 0x3030303
 41[00000000_00000000] nop
 42[46d00011_2006000a] shl.b r4.y, r2.z, 6
 43[42101017_204100c6] (ss)add.u r5.w, r49.z, 65
 44[42100018_204500c6] add.u r6.x, r49.z, 69
 45[200cc019_000000c6] mov.u32u32 r6.y, r49.z
 46[4210001a_200100c6] add.u r6.z, r49.z, 1
 47[42100013_20040011] add.u r4.w, r4.y, 4
 48[42100014_20080011] add.u r5.x, r4.y, 8
 49[42100015_200c0011] add.u r5.y, r4.y, 12
 50[c006001e_04c2c02f] ldg.a.u32 r7.z, g[r2.w+(r5.w<<2)], 4
 51[4210001b_200500c6] add.u r6.w, r49.z, 5
 52[c0060039_04c2c031] ldg.a.u32 r14.y, g[r2.w+(r6.x<<2)], 4
 53[4210001c_00c62009] add.u r7.x, 9, r49.z
 54[c006003d_01c2c033] ldg.a.u32 r15.y, g[r2.w+(r6.y<<2)], 1
 55[c006003e_04c36015] ldg.a.u32 r15.z, g[r3.y+(r2.z<<4)], 4
 56[c0060042_04c3c023] ldg.a.u32 r16.z, g[r3.w+(r4.y<<2)], 4
 57[4210001d_00c6200d] add.u r7.y, 13, r49.z
 58[42100016_20100011] add.u r5.z, r4.y, 16
 59[c0060046_04c3c027] ldg.a.u32 r17.z, g[r3.w+(r4.w<<2)], 4
 60[42100022_20140011] add.u r8.z, r4.y, 20
 61[c006004a_04c3c029] ldg.a.u32 r18.z, g[r3.w+(r5.x<<2)], 4
 62[42100023_20180011] add.u r8.w, r4.y, 24
 63[c006004e_04c3c02b] ldg.a.u32 r19.z, g[r3.w+(r5.y<<2)], 4
 64[c0060052_04c2c035] ldg.a.u32 r20.z, g[r2.w+(r6.z<<2)], 4
 65[42100024_201c0011] add.u r9.x, r4.y, 28
 66[c0060072_04c2c037] ldg.a.u32 r28.z, g[r2.w+(r6.w<<2)], 4
 67[42100029_20200011] add.u r10.y, r4.y, 32
 68[4210002a_20240011] add.u r10.z, r4.y, 36
 69[4210002b_20280011] add.u r10.w, r4.y, 40
 70[4210002c_202c0011] add.u r11.x, r4.y, 44
 71[42100031_20300011] add.u r12.y, r4.y, 48
 72[42100032_20340011] add.u r12.z, r4.y, 52
 73[42100033_20380011] add.u r12.w, r4.y, 56
 74[42100034_203c0011] add.u r13.x, r4.y, 60
 75[42100025_00c62011] add.u r9.y, 17, r49.z
 76[42100026_00c62015] add.u r9.z, 21, r49.z
 77[42100027_00c62019] add.u r9.w, 25, r49.z
 78[42100028_00c6201d] add.u r10.x, 29, r49.z
 79[4210002d_00c62021] add.u r11.y, 33, r49.z
 80[4210002e_00c62025] add.u r11.z, 37, r49.z
 81[4210002f_00c62029] add.u r11.w, 41, r49.z
 82[42100030_00c6202d] add.u r12.x, 45, r49.z
 83[42100035_00c62031] add.u r13.y, 49, r49.z
 84[42100036_00c62035] add.u r13.z, 53, r49.z
 85[42100037_00c62039] add.u r13.w, 57, r49.z
 86[42100038_00c6203d] add.u r14.x, 61, r49.z
 87[53900056_10200042] (sy)and.b r21.z, r16.z, c8.x
 88[200cc0c9_0000001f] mov.u32u32 r50.y, r7.w
 89[200cc0c8_0000001e] mov.u32u32 r50.x, r7.z
 90[200cc0ca_00000020] mov.u32u32 r50.z, r8.x
 91[200cc0cb_00000021] mov.u32u32 r50.w, r8.y
 92[200cc0cc_00000039] mov.u32u32 r51.x, r14.y
 93[200cc0cd_0000003a] mov.u32u32 r51.y, r14.z
 94[200cc0ce_0000003b] mov.u32u32 r51.z, r14.w
 95[200cc0cf_0000003c] mov.u32u32 r51.w, r15.x
 96[200cc001_00000052] mov.u32u32 r0.y, r20.z
 97[6421045a_00123002] shrm r22.z, 2, r16.z, r4.z
 98[4390005d_10200046] and.b r23.y, r17.z, c8.x
 99[6421045b_00123004] shrm r22.w, 4, r16.z, r4.z
100[66ab005c_00046001] dp2acc.mixed.low r23.x, r0.y, r21.z, r1.x
101[200cc001_00000052] mov.u32u32 r0.y, r20.z
102[46d010d1_201000c9] (ss)shl.b r52.y, r50.y, 16
103[471000d5_201000c9] ashr.b r53.y, r50.y, 16
104[46d000d0_201000c8] shl.b r52.x, r50.x, 16
105[471000d4_201000c8] ashr.b r53.x, r50.x, 16
106[46d000d2_201000ca] shl.b r52.z, r50.z, 16
107[471000d6_201000ca] ashr.b r53.z, r50.z, 16
108[46d000d3_201000cb] shl.b r52.w, r50.w, 16
109[471000d7_201000cb] ashr.b r53.w, r50.w, 16
110[46d000dc_201000cc] shl.b r55.x, r51.x, 16
111[471000c0_201000cc] ashr.b r48.x, r51.x, 16
112[46d000dd_201000cd] shl.b r55.y, r51.y, 16
113[471000c1_201000cd] ashr.b r48.y, r51.y, 16
114[46d000de_201000ce] shl.b r55.z, r51.z, 16
115[471000c2_201000ce] ashr.b r48.z, r51.z, 16
116[46d000df_201000cf] shl.b r55.w, r51.w, 16
117[471000c3_201000cf] ashr.b r48.w, r51.w, 16
118[471000d9_201000d1] ashr.b r54.y, r52.y, 16
119[471000d8_201000d0] ashr.b r54.x, r52.x, 16
120[471009da_201000d2] (rpt1)ashr.b r54.z, (r)r52.z, 16
121[47100bc5_201000dc] (rpt3)ashr.b r49.y, (r)r55.x, 16
122[421000d8_00d400d8] add.u r54.x, r54.x, r53.x
123[421000d8_00d900d8] add.u r54.x, r54.x, r54.y
124[421000d8_00d500d8] add.u r54.x, r54.x, r53.y
125[421000d8_00da00d8] add.u r54.x, r54.x, r54.z
126[421000d8_00d600d8] add.u r54.x, r54.x, r53.z
127[421000d8_00db00d8] add.u r54.x, r54.x, r54.w
128[421000d8_00d700d8] add.u r54.x, r54.x, r53.w
129[421000d8_00c500d8] add.u r54.x, r54.x, r49.y
130[421000d8_00c000d8] add.u r54.x, r54.x, r48.x
131[421000d8_00c600d8] add.u r54.x, r54.x, r49.z
132[421000d8_00c100d8] add.u r54.x, r54.x, r48.y
133[421000d8_00c700d8] add.u r54.x, r54.x, r49.w
134[421000d8_00c200d8] add.u r54.x, r54.x, r48.z
135[421000d8_00c800d8] add.u r54.x, r54.x, r50.x
136[421000d8_00c300d8] add.u r54.x, r54.x, r48.w
137[66ae8063_00046052] dp2acc.mixed.low r24.w, r20.z, r23.y, r1.x
138[64230461_00123002] shrm r24.y, 2, r17.z, r4.z
139[43900064_1020004a] and.b r25.x, r18.z, c8.x
140[66ab0056_405c6001] dp2acc.mixed.high r21.z, r0.y, r21.z, r23.x
141[200cc002_00000053] mov.u32u32 r0.z, r20.w
142[66ae805d_40636052] dp2acc.mixed.high r23.y, r20.z, r23.y, r24.w
143[200cc001_00000052] mov.u32u32 r0.y, r20.z
144[66ad0056_00566053] dp2acc.mixed.low r21.z, r20.w, r22.z, r21.z
145[64230462_00123004] shrm r24.z, 4, r17.z, r4.z
146[66b0805d_005d6002] dp2acc.mixed.low r23.y, r0.z, r24.y, r23.y
147[66b2006a_00046001] dp2acc.mixed.low r26.z, r0.y, r25.x, r1.x
148[66ad005a_40566053] dp2acc.mixed.high r22.z, r20.w, r22.z, r21.z
149[200cc002_00000053] mov.u32u32 r0.z, r20.w
150[200cc001_00000052] mov.u32u32 r0.y, r20.z
151[64250468_00123002] shrm r26.x, 2, r18.z, r4.z
152[66ad805a_005a6054] dp2acc.mixed.low r22.z, r21.x, r22.w, r22.z
153[64210442_00123006] shrm r16.z, 6, r16.z, r4.z
154[66b08061_405d6002] dp2acc.mixed.high r24.y, r0.z, r24.y, r23.y
155[66b20064_406a6001] dp2acc.mixed.high r25.x, r0.y, r25.x, r26.z
156[66ad805b_405a6054] dp2acc.mixed.high r22.w, r21.x, r22.w, r22.z
157[43900057_10200043] and.b r21.w, r16.w, c8.x
158[66b10061_00616054] dp2acc.mixed.low r24.y, r21.x, r24.z, r24.y
159[66b40064_00646053] dp2acc.mixed.low r25.x, r20.w, r26.x, r25.x
160[66a1005b_005b6055] dp2acc.mixed.low r22.w, r21.y, r16.z, r22.w
161[64250469_00123004] shrm r26.y, 4, r18.z, r4.z
162[64230446_00123006] shrm r17.z, 6, r17.z, r4.z
163[66b10062_40616054] dp2acc.mixed.high r24.z, r21.x, r24.z, r24.y
164[66b40068_40646053] dp2acc.mixed.high r26.x, r20.w, r26.x, r25.x
165[66a10042_405b6055] dp2acc.mixed.high r16.z, r21.y, r16.z, r22.w
166[64218476_00123002] shrm r29.z, 2, r16.w, r4.z
167[66a30062_00626055] dp2acc.mixed.low r24.z, r21.y, r17.z, r24.z
168[66b48068_00686054] dp2acc.mixed.low r26.x, r21.x, r26.y, r26.x
169[66ab8042_00426072] dp2acc.mixed.low r16.z, r28.z, r21.w, r16.z
170[4390005e_10200047] and.b r23.z, r17.w, c8.x
171[200cc01f_00000072] mov.u32u32 r7.w, r28.z
172[6425044a_00123006] shrm r18.z, 6, r18.z, r4.z
173[66a30046_40626055] dp2acc.mixed.high r17.z, r21.y, r17.z, r24.z
174[66b48069_40686054] dp2acc.mixed.high r26.y, r21.x, r26.y, r26.x
175[66ab8057_40426072] dp2acc.mixed.high r21.w, r28.z, r21.w, r16.z
176[64218477_00123004] shrm r29.w, 4, r16.w, r4.z
177[66af0046_0046601f] dp2acc.mixed.low r17.z, r7.w, r23.z, r17.z
178[66a50069_00696055] dp2acc.mixed.low r26.y, r21.y, r18.z, r26.y
179[66bb0057_00576073] dp2acc.mixed.low r21.w, r28.w, r29.z, r21.w
180[200cc01f_00000072] mov.u32u32 r7.w, r28.z
181[64238478_00123002] shrm r30.x, 2, r17.w, r4.z
182[43900065_1020004b] and.b r25.y, r18.w, c8.x
183[66a5004a_40696055] dp2acc.mixed.high r18.z, r21.y, r18.z, r26.y
184[66bb0076_40576073] dp2acc.mixed.high r29.z, r28.w, r29.z, r21.w
185[66af005e_4046601f] dp2acc.mixed.high r23.z, r7.w, r23.z, r17.z
186[64238479_00123004] shrm r30.y, 4, r17.w, r4.z
187[66b2804a_004a6072] dp2acc.mixed.low r18.z, r28.z, r25.y, r18.z
188[66bb8076_00766074] dp2acc.mixed.low r29.z, r29.x, r29.w, r29.z
189[66bc005e_005e6073] dp2acc.mixed.low r23.z, r28.w, r30.x, r23.z
190[6425847a_00123002] shrm r30.z, 2, r18.w, r4.z
191[200cc01e_00000075] mov.u32u32 r7.z, r29.y
192[64218443_00123006] shrm r16.w, 6, r16.w, r4.z
193[66b28065_404a6072] dp2acc.mixed.high r25.y, r28.z, r25.y, r18.z
194[66bb8077_40766074] dp2acc.mixed.high r29.w, r29.x, r29.w, r29.z
195[66bc0078_405e6073] dp2acc.mixed.high r30.x, r28.w, r30.x, r23.z
196[6425847b_00123004] shrm r30.w, 4, r18.w, r4.z
197[66bd0065_00656073] dp2acc.mixed.low r25.y, r28.w, r30.z, r25.y
198[66a18077_0077601e] dp2acc.mixed.low r29.w, r7.z, r16.w, r29.w
199[66bc8078_00786074] dp2acc.mixed.low r30.x, r29.x, r30.y, r30.x
200[200cc01e_00000075] mov.u32u32 r7.z, r29.y
201[64238447_00123006] shrm r17.w, 6, r17.w, r4.z
202[66bd007a_40656073] dp2acc.mixed.high r30.z, r28.w, r30.z, r25.y
203[66bc8079_40786074] dp2acc.mixed.high r30.y, r29.x, r30.y, r30.x
204[66a18043_4077601e] dp2acc.mixed.high r16.w, r7.z, r16.w, r29.w
205[200cc01e_00000075] mov.u32u32 r7.z, r29.y
206[66bd807a_007a6074] dp2acc.mixed.low r30.z, r29.x, r30.w, r30.z
207[6425844b_00123006] shrm r18.w, 6, r18.w, r4.z
208[4390006b_1020004e] and.b r26.w, r19.z, c8.x
209[66a38079_0079601e] dp2acc.mixed.low r30.y, r7.z, r17.w, r30.y
210[200cc01e_00000075] mov.u32u32 r7.z, r29.y
211[66bd807b_407a6074] dp2acc.mixed.high r30.w, r29.x, r30.w, r30.z
212[66b58071_00046052] dp2acc.mixed.low r28.y, r20.z, r26.w, r1.x
213[6427046f_00123002] shrm r27.w, 2, r19.z, r4.z
214[66a38047_4079601e] dp2acc.mixed.high r17.w, r7.z, r17.w, r30.y
215[200cc01e_00000075] mov.u32u32 r7.z, r29.y
216[66b58052_40716052] dp2acc.mixed.high r20.z, r20.z, r26.w, r28.y
217[64270470_00123004] shrm r28.x, 4, r19.z, r4.z
218[6427044e_00123006] shrm r19.z, 6, r19.z, r4.z
219[66a5807b_007b601e] dp2acc.mixed.low r30.w, r7.z, r18.w, r30.w
220[200cc01e_00000075] mov.u32u32 r7.z, r29.y
221[66b78052_00526053] dp2acc.mixed.low r20.z, r20.w, r27.w, r20.z
222[4390006c_1020004f] and.b r27.x, r19.w, c8.x
223[6427847c_00123002] shrm r31.x, 2, r19.w, r4.z
224[66a5804b_407b601e] dp2acc.mixed.high r18.w, r7.z, r18.w, r30.w
225[c006001e_04c2c039] ldg.a.u32 r7.z, g[r2.w+(r7.x<<2)], 4
226[c0060039_04c2c03b] ldg.a.u32 r14.y, g[r2.w+(r7.y<<2)], 4
227[66b78053_40526053] dp2acc.mixed.high r20.w, r20.w, r27.w, r20.z
228[6427847d_00123004] shrm r31.y, 4, r19.w, r4.z
229[6427844f_00123006] shrm r19.w, 6, r19.w, r4.z
230[43900058_10200044] and.b r22.x, r17.x, c8.x
231[66b80053_00536054] dp2acc.mixed.low r20.w, r21.x, r28.x, r20.w
232[4390005f_10200048] and.b r23.w, r18.x, c8.x
233[43900066_1020004c] and.b r25.z, r19.x, c8.x
234[4390006d_10200050] and.b r27.y, r20.x, c8.x
235[66b80054_40536054] dp2acc.mixed.high r21.x, r21.x, r28.x, r20.w
236[6422047e_00123002] shrm r31.z, 2, r17.x, r4.z
237[6426040a_00123002] shrm r2.z, 2, r19.x, r4.z
238[6428040e_00123002] shrm r3.z, 2, r20.x, r4.z
239[66a70054_00546055] dp2acc.mixed.low r21.x, r21.y, r19.z, r21.x
240[64240401_00123002] shrm r0.y, 2, r18.x, r4.z
241[6422047f_00123004] shrm r31.w, 4, r17.x, r4.z
242[6426040d_00123004] shrm r3.y, 4, r19.x, r4.z
243[66a70055_40546055] dp2acc.mixed.high r21.y, r21.y, r19.z, r21.x
244[64280411_00123004] shrm r4.y, 4, r20.x, r4.z
245[64240402_00123004] shrm r0.z, 4, r18.x, r4.z
246[64220444_00123006] shrm r17.x, 6, r17.x, r4.z
247[66b60055_00556072] dp2acc.mixed.low r21.y, r28.z, r27.x, r21.y
248[6426044c_00123006] shrm r19.x, 6, r19.x, r4.z
249[64280450_00123006] shrm r20.x, 6, r20.x, r4.z
250[64240448_00123006] shrm r18.x, 6, r18.x, r4.z
251[66b60072_40556072] dp2acc.mixed.high r28.z, r28.z, r27.x, r21.y
252[43900059_10200045] and.b r22.y, r17.y, c8.x
253[43900060_10200049] and.b r24.x, r18.y, c8.x
254[43900067_1020004d] and.b r25.w, r19.y, c8.x
255[66be0072_00726073] dp2acc.mixed.low r28.z, r28.w, r31.x, r28.z
256[4390006e_10200051] and.b r27.z, r20.y, c8.x
257[64228413_00123002] shrm r4.w, 2, r17.y, r4.z
258[64268418_00123002] shrm r6.x, 2, r19.y, r4.z
259[66be0073_40726073] dp2acc.mixed.high r28.w, r28.w, r31.x, r28.z
260[64248415_00123002] shrm r5.y, 2, r18.y, r4.z
261[6428841a_00123002] shrm r6.z, 2, r20.y, r4.z
262[64248417_00123004] shrm r5.w, 4, r18.y, r4.z
263[66be8073_00736074] dp2acc.mixed.low r28.w, r29.x, r31.y, r28.w
264[64268419_00123004] shrm r6.y, 4, r19.y, r4.z
265[64228414_00123004] shrm r5.x, 4, r17.y, r4.z
266[6428841b_00123004] shrm r6.w, 4, r20.y, r4.z
267[66be8074_40736074] dp2acc.mixed.high r29.x, r29.x, r31.y, r28.w
268[64248449_00123006] shrm r18.y, 6, r18.y, r4.z
269[6426844d_00123006] shrm r19.y, 6, r19.y, r4.z
270[64228445_00123006] shrm r17.y, 6, r17.y, r4.z
271[66a78074_00746075] dp2acc.mixed.low r29.x, r29.y, r19.w, r29.x
272[64288451_00123006] shrm r20.y, 6, r20.y, r4.z
273[4070093e_003d003e] (rpt1)mul.f r15.z, (r)r15.z, r15.y
274[66a78075_40746075] dp2acc.mixed.high r29.y, r29.y, r19.w, r29.x
275[40700940_003d0040] (rpt1)mul.f r16.x, (r)r16.x, r15.y
276[76ac0043_0043601e] (sy)dp2acc.mixed.low r16.w, r7.z, r22.x, r16.w
277[66af8047_0047601e] dp2acc.mixed.low r17.w, r7.z, r23.w, r17.w
278[66b3004b_004b601e] dp2acc.mixed.low r18.w, r7.z, r25.z, r18.w
279[66b68075_0075601e] dp2acc.mixed.low r29.y, r7.z, r27.y, r29.y
280[200cc01c_0000001f] mov.u32u32 r7.x, r7.w
281[66ac0058_4043601e] dp2acc.mixed.high r22.x, r7.z, r22.x, r16.w
282[66af805f_4047601e] dp2acc.mixed.high r23.w, r7.z, r23.w, r17.w
283[66b30066_404b601e] dp2acc.mixed.high r25.z, r7.z, r25.z, r18.w
284[66b6801e_4075601e] dp2acc.mixed.high r7.z, r7.z, r27.y, r29.y
285[66bf0058_0058601f] dp2acc.mixed.low r22.x, r7.w, r31.z, r22.x
286[6680805f_005f601c] dp2acc.mixed.low r23.w, r7.x, r0.y, r23.w
287[66850066_0066601f] dp2acc.mixed.low r25.z, r7.w, r2.z, r25.z
288[6687001e_001e601f] dp2acc.mixed.low r7.z, r7.w, r3.z, r7.z
289[200cc01c_0000001f] mov.u32u32 r7.x, r7.w
290[66bf007e_4058601f] dp2acc.mixed.high r31.z, r7.w, r31.z, r22.x
291[6685000a_4066601f] dp2acc.mixed.high r2.z, r7.w, r2.z, r25.z
292[6687001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r3.z, r7.z
293[66808001_405f601c] dp2acc.mixed.high r0.y, r7.x, r0.y, r23.w
294[66bf807e_007e6020] dp2acc.mixed.low r31.z, r8.x, r31.w, r31.z
295[6686800a_000a6020] dp2acc.mixed.low r2.z, r8.x, r3.y, r2.z
296[6688801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r4.y, r7.w
297[66810001_00016020] dp2acc.mixed.low r0.y, r8.x, r0.z, r0.y
298[66bf807f_407e6020] dp2acc.mixed.high r31.w, r8.x, r31.w, r31.z
299[6686880d_400a6020] (nop1) dp2acc.mixed.high r3.y, r8.x, r3.y, r2.z
300[66810002_40016020] dp2acc.mixed.high r0.z, r8.x, r0.z, r0.y
301[66888020_401f6020] dp2acc.mixed.high r8.x, r8.x, r4.y, r7.w
302[66a2007f_007f6021] dp2acc.mixed.low r31.w, r8.y, r17.x, r31.w
303[66a6000d_000d6021] dp2acc.mixed.low r3.y, r8.y, r19.x, r3.y
304[66a40002_00026021] dp2acc.mixed.low r0.z, r8.y, r18.x, r0.z
305[66a80020_00206021] dp2acc.mixed.low r8.x, r8.y, r20.x, r8.x
306[66a20044_407f6021] dp2acc.mixed.high r17.x, r8.y, r17.x, r31.w
307[66a6004c_400d6021] dp2acc.mixed.high r19.x, r8.y, r19.x, r3.y
308[66a40048_40026021] dp2acc.mixed.high r18.x, r8.y, r18.x, r0.z
309[66a80021_40206021] dp2acc.mixed.high r8.y, r8.y, r20.x, r8.x
310[66ac8044_00446039] dp2acc.mixed.low r17.x, r14.y, r22.y, r17.x
311[66b3804c_004c6039] dp2acc.mixed.low r19.x, r14.y, r25.w, r19.x
312[66b00048_00486039] dp2acc.mixed.low r18.x, r14.y, r24.x, r18.x
313[66b70021_00216039] dp2acc.mixed.low r8.y, r14.y, r27.z, r8.y
314[66ac8059_40446039] dp2acc.mixed.high r22.y, r14.y, r22.y, r17.x
315[66b38067_404c6039] dp2acc.mixed.high r25.w, r14.y, r25.w, r19.x
316[66b00060_40486039] dp2acc.mixed.high r24.x, r14.y, r24.x, r18.x
317[66b70039_40216039] dp2acc.mixed.high r14.y, r14.y, r27.z, r8.y
318[66898059_0059603a] dp2acc.mixed.low r22.y, r14.z, r4.w, r22.y
319[668c0067_0067603a] dp2acc.mixed.low r25.w, r14.z, r6.x, r25.w
320[668a8060_0060603a] dp2acc.mixed.low r24.x, r14.z, r5.y, r24.x
321[668d0039_0039603a] dp2acc.mixed.low r14.y, r14.z, r6.z, r14.y
322[200cc002_0000003b] mov.u32u32 r0.z, r14.w
323[66898013_4059603a] dp2acc.mixed.high r4.w, r14.z, r4.w, r22.y
324[668c0018_4067603a] dp2acc.mixed.high r6.x, r14.z, r6.x, r25.w
325[668a8015_4060603a] dp2acc.mixed.high r5.y, r14.z, r5.y, r24.x
326[668d003a_4039603a] dp2acc.mixed.high r14.z, r14.z, r6.z, r14.y
327[668a0013_0013603b] dp2acc.mixed.low r4.w, r14.w, r5.x, r4.w
328[668c8018_0018603b] dp2acc.mixed.low r6.x, r14.w, r6.y, r6.x
329[668b8015_00156002] dp2acc.mixed.low r5.y, r0.z, r5.w, r5.y
330[668d803a_003a603b] dp2acc.mixed.low r14.z, r14.w, r6.w, r14.z
331[200cc002_0000003b] mov.u32u32 r0.z, r14.w
332[668a0014_4013603b] dp2acc.mixed.high r5.x, r14.w, r5.x, r4.w
333[668c8019_4018603b] dp2acc.mixed.high r6.y, r14.w, r6.y, r6.x
334[668d803b_403a603b] dp2acc.mixed.high r14.w, r14.w, r6.w, r14.z
335[668b8017_40156002] dp2acc.mixed.high r5.w, r0.z, r5.w, r5.y
336[66a28014_0014603c] dp2acc.mixed.low r5.x, r15.x, r17.y, r5.x
337[66a68019_0019603c] dp2acc.mixed.low r6.y, r15.x, r19.y, r6.y
338[66a8803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r20.y, r14.w
339[66a48017_0017603c] dp2acc.mixed.low r5.w, r15.x, r18.y, r5.w
340[66a28045_4014603c] dp2acc.mixed.high r17.y, r15.x, r17.y, r5.x
341[66a6884d_4019603c] (nop1) dp2acc.mixed.high r19.y, r15.x, r19.y, r6.y
342[66a48049_4017603c] dp2acc.mixed.high r18.y, r15.x, r18.y, r5.w
343[66a8803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r20.y, r14.w
344[c006004e_04c3c02d] ldg.a.u32 r19.z, g[r3.w+(r5.z<<2)], 4
345[c0060052_04c3c045] ldg.a.u32 r20.z, g[r3.w+(r8.z<<2)], 4
346[c0060056_04c3c047] ldg.a.u32 r21.z, g[r3.w+(r8.w<<2)], 4
347[c006005a_04c3c049] ldg.a.u32 r22.z, g[r3.w+(r9.x<<2)], 4
348[c006005e_04c2c04b] ldg.a.u32 r23.z, g[r2.w+(r9.y<<2)], 4
349[c006007a_04c2c04d] ldg.a.u32 r30.z, g[r2.w+(r9.z<<2)], 4
350[53900068_10200052] (sy)and.b r26.x, r20.z, c8.x
351[6429046c_00123002] shrm r27.x, 2, r20.z, r4.z
352[6429046d_00123004] shrm r27.y, 4, r20.z, r4.z
353[64290452_00123006] shrm r20.z, 6, r20.z, r4.z
354[66b40049_0049605e] dp2acc.mixed.low r18.y, r23.z, r26.x, r18.y
355[43900062_1020004e] and.b r24.z, r19.z, c8.x
356[43900069_10200053] and.b r26.y, r20.w, c8.x
357[4390006e_10200056] and.b r27.z, r21.z, c8.x
358[66b40068_4049605e] dp2acc.mixed.high r26.x, r23.z, r26.x, r18.y
359[43900074_1020005a] and.b r29.x, r22.z, c8.x
360[200cc001_0000005e] mov.u32u32 r0.y, r23.z
361[66b10045_0045605e] dp2acc.mixed.low r17.y, r23.z, r24.z, r17.y
362[66b60068_0068605f] dp2acc.mixed.low r26.x, r23.w, r27.x, r26.x
363[66b7004d_004d605e] dp2acc.mixed.low r19.y, r23.z, r27.z, r19.y
364[66ba003c_003c6001] dp2acc.mixed.low r15.x, r0.y, r29.x, r15.x
365[200cc001_0000005e] mov.u32u32 r0.y, r23.z
366[66b6006c_4068605f] dp2acc.mixed.high r27.x, r23.w, r27.x, r26.x
367[200cc024_0000007b] mov.u32u32 r9.x, r30.w
368[66b10062_4045605e] dp2acc.mixed.high r24.z, r23.z, r24.z, r17.y
369[66b7006e_404d605e] dp2acc.mixed.high r27.z, r23.z, r27.z, r19.y
370[66b6806c_006c6060] dp2acc.mixed.low r27.x, r24.x, r27.y, r27.x
371[66ba005e_403c6001] dp2acc.mixed.high r23.z, r0.y, r29.x, r15.x
372[64298401_00123002] shrm r0.y, 2, r20.w, r4.z
373[64270466_00123002] shrm r25.z, 2, r19.z, r4.z
374[66b6806d_406c6060] dp2acc.mixed.high r27.y, r24.x, r27.y, r27.x
375[642b0472_00123002] shrm r28.z, 2, r21.z, r4.z
376[64270467_00123004] shrm r25.w, 4, r19.z, r4.z
377[66b30062_0062605f] dp2acc.mixed.low r24.z, r23.w, r25.z, r24.z
378[66a9006d_006d6061] dp2acc.mixed.low r27.y, r24.y, r20.z, r27.y
379[66b9006e_006e605f] dp2acc.mixed.low r27.z, r23.w, r28.z, r27.z
380[642b0473_00123004] shrm r28.w, 4, r21.z, r4.z
381[66b30066_4062605f] dp2acc.mixed.high r25.z, r23.w, r25.z, r24.z
382[66a90052_406d6061] dp2acc.mixed.high r20.z, r24.y, r20.z, r27.y
383[66b90072_406e605f] dp2acc.mixed.high r28.z, r23.w, r28.z, r27.z
384[642d0478_00123002] shrm r30.x, 2, r22.z, r4.z
385[66b38066_00666060] dp2acc.mixed.low r25.z, r24.x, r25.w, r25.z
386[66b48052_0052607a] dp2acc.mixed.low r20.z, r30.z, r26.y, r20.z
387[66b98072_00726060] dp2acc.mixed.low r28.z, r24.x, r28.w, r28.z
388[6427044e_00123006] shrm r19.z, 6, r19.z, r4.z
389[642b0456_00123006] shrm r21.z, 6, r21.z, r4.z
390[66b48069_4052607a] dp2acc.mixed.high r26.y, r30.z, r26.y, r20.z
391[66b38067_40666060] dp2acc.mixed.high r25.w, r24.x, r25.w, r25.z
392[66b98073_40726060] dp2acc.mixed.high r28.w, r24.x, r28.w, r28.z
393[66bc005e_005e605f] dp2acc.mixed.low r23.z, r23.w, r30.x, r23.z
394[66808069_00696024] dp2acc.mixed.low r26.y, r9.x, r0.y, r26.y
395[200cc024_0000007b] mov.u32u32 r9.x, r30.w
396[66a70067_00676061] dp2acc.mixed.low r25.w, r24.y, r19.z, r25.w
397[66ab0073_00736061] dp2acc.mixed.low r28.w, r24.y, r21.z, r28.w
398[43900063_1020004f] and.b r24.w, r19.w, c8.x
399[66808001_40696024] dp2acc.mixed.high r0.y, r9.x, r0.y, r26.y
400[c0060023_04c2c04f] ldg.a.u32 r8.w, g[r2.w+(r9.w<<2)], 4
401[c0060039_04c2c051] ldg.a.u32 r14.y, g[r2.w+(r10.x<<2)], 4
402[c0060042_04c3c053] ldg.a.u32 r16.z, g[r3.w+(r10.y<<2)], 4
403[c0060046_04c3c055] ldg.a.u32 r17.z, g[r3.w+(r10.z<<2)], 4
404[c006004a_04c3c057] ldg.a.u32 r18.z, g[r3.w+(r10.w<<2)], 4
405[4390006f_10200057] and.b r27.w, r21.w, c8.x
406[642d0479_00123004] shrm r30.y, 4, r22.z, r4.z
407[66bc005f_405e605f] dp2acc.mixed.high r23.w, r23.w, r30.x, r23.z
408[66a7004e_40676061] dp2acc.mixed.high r19.z, r24.y, r19.z, r25.w
409[66ab0056_40736061] dp2acc.mixed.high r21.z, r24.y, r21.z, r28.w
410[6427847e_00123002] shrm r31.z, 2, r19.w, r4.z
411[66bc805f_005f6060] dp2acc.mixed.low r23.w, r24.x, r30.y, r23.w
412[66b1804e_004e607a] dp2acc.mixed.low r19.z, r30.z, r24.w, r19.z
413[66b78056_0056607a] dp2acc.mixed.low r21.z, r30.z, r27.w, r21.z
414[642b840a_00123002] shrm r2.z, 2, r21.w, r4.z
415[642d045a_00123006] shrm r22.z, 6, r22.z, r4.z
416[66bc8060_405f6060] dp2acc.mixed.high r24.x, r24.x, r30.y, r23.w
417[66b18063_404e607a] dp2acc.mixed.high r24.w, r30.z, r24.w, r19.z
418[66b7806f_4056607a] dp2acc.mixed.high r27.w, r30.z, r27.w, r21.z
419[6427847f_00123004] shrm r31.w, 4, r19.w, r4.z
420[66ad0060_00606061] dp2acc.mixed.low r24.x, r24.y, r22.z, r24.x
421[66bf0063_0063607b] dp2acc.mixed.low r24.w, r30.w, r31.z, r24.w
422[6685006f_006f607b] dp2acc.mixed.low r27.w, r30.w, r2.z, r27.w
423[642b840d_00123004] shrm r3.y, 4, r21.w, r4.z
424[43900075_1020005b] and.b r29.y, r22.w, c8.x
425[66ad0061_40606061] dp2acc.mixed.high r24.y, r24.y, r22.z, r24.x
426[66bf007e_4063607b] dp2acc.mixed.high r31.z, r30.w, r31.z, r24.w
427[6685000a_406f607b] dp2acc.mixed.high r2.z, r30.w, r2.z, r27.w
428[64298402_00123004] shrm r0.z, 4, r20.w, r4.z
429[66ba8061_0061607a] dp2acc.mixed.low r24.y, r30.z, r29.y, r24.y
430[66bf807e_007e607c] dp2acc.mixed.low r31.z, r31.x, r31.w, r31.z
431[6686800a_000a607c] dp2acc.mixed.low r2.z, r31.x, r3.y, r2.z
432[642d840e_00123002] shrm r3.z, 2, r22.w, r4.z
433[6427844f_00123006] shrm r19.w, 6, r19.w, r4.z
434[66ba807a_4061607a] dp2acc.mixed.high r30.z, r30.z, r29.y, r24.y
435[66bf807f_407e607c] dp2acc.mixed.high r31.w, r31.x, r31.w, r31.z
436[6686800d_400a607c] dp2acc.mixed.high r3.y, r31.x, r3.y, r2.z
437[200cc00a_0000007d] mov.u32u32 r2.z, r31.y
438[66810001_0001607c] dp2acc.mixed.low r0.y, r31.x, r0.z, r0.y
439[6687007a_007a607b] dp2acc.mixed.low r30.z, r30.w, r3.z, r30.z
440[43900064_10200050] and.b r25.x, r20.x, c8.x
441[66a7807f_007f600a] dp2acc.mixed.low r31.w, r2.z, r19.w, r31.w
442[200cc00a_0000007d] mov.u32u32 r2.z, r31.y
443[642d8411_00123004] shrm r4.y, 4, r22.w, r4.z
444[64298453_00123006] shrm r20.w, 6, r20.w, r4.z
445[66810002_4001607c] dp2acc.mixed.high r0.z, r31.x, r0.z, r0.y
446[6687007b_407a607b] dp2acc.mixed.high r30.w, r30.w, r3.z, r30.z
447[66a7804f_407f600a] dp2acc.mixed.high r19.w, r2.z, r19.w, r31.w
448[64280413_00123002] shrm r4.w, 2, r20.x, r4.z
449[66a98002_0002607d] dp2acc.mixed.low r0.z, r31.y, r20.w, r0.z
450[6688807b_007b607c] dp2acc.mixed.low r30.w, r31.x, r4.y, r30.w
451[4390006a_10200054] and.b r26.z, r21.x, c8.x
452[642b8457_00123006] shrm r21.w, 6, r21.w, r4.z
453[642d845b_00123006] shrm r22.w, 6, r22.w, r4.z
454[66a98053_4002607d] dp2acc.mixed.high r20.w, r31.y, r20.w, r0.z
455[6688807c_407b607c] dp2acc.mixed.high r31.x, r31.x, r4.y, r30.w
456[200cc002_0000007d] mov.u32u32 r0.z, r31.y
457[64280414_00123004] shrm r5.x, 4, r20.x, r4.z
458[642a0415_00123002] shrm r5.y, 2, r21.x, r4.z
459[66ad807c_007c607d] dp2acc.mixed.low r31.x, r31.y, r22.w, r31.x
460[66ab800d_000d6002] dp2acc.mixed.low r3.y, r0.z, r21.w, r3.y
461[200cc002_0000007d] mov.u32u32 r0.z, r31.y
462[43900070_10200058] and.b r28.x, r22.x, c8.x
463[43900076_1020005c] and.b r29.z, r23.x, c8.x
464[66ad807d_407c607d] dp2acc.mixed.high r31.y, r31.y, r22.w, r31.x
465[66ab8057_400d6002] dp2acc.mixed.high r21.w, r0.z, r21.w, r3.y
466[642a0416_00123004] shrm r5.z, 4, r21.x, r4.z
467[642c0417_00123002] shrm r5.w, 2, r22.x, r4.z
468[642e0419_00123002] shrm r6.y, 2, r23.x, r4.z
469[64280450_00123006] shrm r20.x, 6, r20.x, r4.z
470[642c0418_00123004] shrm r6.x, 4, r22.x, r4.z
471[642e041a_00123004] shrm r6.z, 4, r23.x, r4.z
472[642a0454_00123006] shrm r21.x, 6, r21.x, r4.z
473[642c0458_00123006] shrm r22.x, 6, r22.x, r4.z
474[642e045c_00123006] shrm r23.x, 6, r23.x, r4.z
475[43900065_10200051] and.b r25.y, r20.y, c8.x
476[4390006b_10200055] and.b r26.w, r21.y, c8.x
477[43900071_10200059] and.b r28.y, r22.y, c8.x
478[43900077_1020005d] and.b r29.w, r23.y, c8.x
479[6428841b_00123002] shrm r6.w, 2, r20.y, r4.z
480[642a841d_00123002] shrm r7.y, 2, r21.y, r4.z
481[642c841f_00123002] shrm r7.w, 2, r22.y, r4.z
482[642e8421_00123002] shrm r8.y, 2, r23.y, r4.z
483[6428841c_00123004] shrm r7.x, 4, r20.y, r4.z
484[642a841e_00123004] shrm r7.z, 4, r21.y, r4.z
485[642c8420_00123004] shrm r8.x, 4, r22.y, r4.z
486[642e8422_00123004] shrm r8.z, 4, r23.y, r4.z
487[64288451_00123006] shrm r20.y, 6, r20.y, r4.z
488[642a8455_00123006] shrm r21.y, 6, r21.y, r4.z
489[642c8459_00123006] shrm r22.y, 6, r22.y, r4.z
490[642e845d_00123006] shrm r23.y, 6, r23.y, r4.z
491[76b2004f_004f6023] (sy)dp2acc.mixed.low r19.w, r8.w, r25.x, r19.w
492[66b50053_00536023] dp2acc.mixed.low r20.w, r8.w, r26.z, r20.w
493[66bb007d_007d6023] dp2acc.mixed.low r31.y, r8.w, r29.z, r31.y
494[66b80057_00576023] dp2acc.mixed.low r21.w, r8.w, r28.x, r21.w
495[66b20064_404f6023] dp2acc.mixed.high r25.x, r8.w, r25.x, r19.w
496[66b5006a_40536023] dp2acc.mixed.high r26.z, r8.w, r26.z, r20.w
497[200cc001_00000026] mov.u32u32 r0.y, r9.z
498[66b80070_40576023] dp2acc.mixed.high r28.x, r8.w, r28.x, r21.w
499[66898064_00646024] dp2acc.mixed.low r25.x, r9.x, r4.w, r25.x
500[668a806a_006a6024] dp2acc.mixed.low r26.z, r9.x, r5.y, r26.z
501[66bb0023_407d6023] dp2acc.mixed.high r8.w, r8.w, r29.z, r31.y
502[668b8070_00706024] dp2acc.mixed.low r28.x, r9.x, r5.w, r28.x
503[66898013_40646024] dp2acc.mixed.high r4.w, r9.x, r4.w, r25.x
504[668a8015_406a6024] dp2acc.mixed.high r5.y, r9.x, r5.y, r26.z
505[668c8023_00236024] dp2acc.mixed.low r8.w, r9.x, r6.y, r8.w
506[668b8017_40706024] dp2acc.mixed.high r5.w, r9.x, r5.w, r28.x
507[668a0013_00136025] dp2acc.mixed.low r4.w, r9.y, r5.x, r4.w
508[668b0015_00156025] dp2acc.mixed.low r5.y, r9.y, r5.z, r5.y
509[668c8024_40236024] dp2acc.mixed.high r9.x, r9.x, r6.y, r8.w
510[668c0017_00176025] dp2acc.mixed.low r5.w, r9.y, r6.x, r5.w
511[668a0014_40136025] dp2acc.mixed.high r5.x, r9.y, r5.x, r4.w
512[668b0016_40156025] dp2acc.mixed.high r5.z, r9.y, r5.z, r5.y
513[668d0024_00246025] dp2acc.mixed.low r9.x, r9.y, r6.z, r9.x
514[668c0018_40176025] dp2acc.mixed.high r6.x, r9.y, r6.x, r5.w
515[66a80014_00146001] dp2acc.mixed.low r5.x, r0.y, r20.x, r5.x
516[200cc001_00000026] mov.u32u32 r0.y, r9.z
517[668d0025_40246025] dp2acc.mixed.high r9.y, r9.y, r6.z, r9.x
518[43900068_10200046] and.b r26.x, r17.z, c8.x
519[6423046c_00123002] shrm r27.x, 2, r17.z, r4.z
520[66a80050_40146001] dp2acc.mixed.high r20.x, r0.y, r20.x, r5.x
521[200cc001_00000026] mov.u32u32 r0.y, r9.z
522[66ae0025_00256026] dp2acc.mixed.low r9.y, r9.z, r23.x, r9.y
523[6423046d_00123004] shrm r27.y, 4, r17.z, r4.z
524[66b28050_00506039] dp2acc.mixed.low r20.x, r14.y, r25.y, r20.x
525[66aa0016_00166001] dp2acc.mixed.low r5.z, r0.y, r21.x, r5.z
526[200cc001_00000026] mov.u32u32 r0.y, r9.z
527[64230446_00123006] shrm r17.z, 6, r17.z, r4.z
528[66b28065_40506039] dp2acc.mixed.high r25.y, r14.y, r25.y, r20.x
529[43900062_10200042] and.b r24.z, r16.z, c8.x
530[66aa0054_40166001] dp2acc.mixed.high r21.x, r0.y, r21.x, r5.z
531[200cc001_00000026] mov.u32u32 r0.y, r9.z
532[668d8065_0065603a] dp2acc.mixed.low r25.y, r14.z, r6.w, r25.y
533[43900069_10200047] and.b r26.y, r17.w, c8.x
534[66b58054_00546039] dp2acc.mixed.low r21.x, r14.y, r26.w, r21.x
535[66ac0018_00186001] dp2acc.mixed.low r6.x, r0.y, r22.x, r6.x
536[200cc001_00000026] mov.u32u32 r0.y, r9.z
537[66ae0026_40256026] dp2acc.mixed.high r9.z, r9.z, r23.x, r9.y
538[66b5806b_40546039] dp2acc.mixed.high r26.w, r14.y, r26.w, r21.x
539[668d801b_4065603a] dp2acc.mixed.high r6.w, r14.z, r6.w, r25.y
540[66ac0058_40186001] dp2acc.mixed.high r22.x, r0.y, r22.x, r6.x
541[66bb8026_00266039] dp2acc.mixed.low r9.z, r14.y, r29.w, r9.z
542[668e806b_006b603a] dp2acc.mixed.low r26.w, r14.z, r7.y, r26.w
543[668e001b_001b603b] dp2acc.mixed.low r6.w, r14.w, r7.x, r6.w
544[66b88058_00586039] dp2acc.mixed.low r22.x, r14.y, r28.y, r22.x
545[4390006e_1020004a] and.b r27.z, r18.z, c8.x
546[668e801d_406b603a] dp2acc.mixed.high r7.y, r14.z, r7.y, r26.w
547[668e001c_401b603b] dp2acc.mixed.high r7.x, r14.w, r7.x, r6.w
548[66b88071_40586039] dp2acc.mixed.high r28.y, r14.y, r28.y, r22.x
549[66bb8039_40266039] dp2acc.mixed.high r14.y, r14.y, r29.w, r9.z
550[668f001d_001d603b] dp2acc.mixed.low r7.y, r14.w, r7.z, r7.y
551[66a8801c_001c603c] dp2acc.mixed.low r7.x, r15.x, r20.y, r7.x
552[668f8071_0071603a] dp2acc.mixed.low r28.y, r14.z, r7.w, r28.y
553[66908039_0039603a] dp2acc.mixed.low r14.y, r14.z, r8.y, r14.y
554[668f001e_401d603b] dp2acc.mixed.high r7.z, r14.w, r7.z, r7.y
555[66a88051_401c603c] dp2acc.mixed.high r20.y, r15.x, r20.y, r7.x
556[668f801f_4071603a] dp2acc.mixed.high r7.w, r14.z, r7.w, r28.y
557[6690803a_4039603a] dp2acc.mixed.high r14.z, r14.z, r8.y, r14.y
558[66aa801e_001e603c] dp2acc.mixed.low r7.z, r15.x, r21.y, r7.z
559[64210466_00123002] shrm r25.z, 2, r16.z, r4.z
560[6690001f_001f603b] dp2acc.mixed.low r7.w, r14.w, r8.x, r7.w
561[6691003a_003a603b] dp2acc.mixed.low r14.z, r14.w, r8.z, r14.z
562[66aa8055_401e603c] dp2acc.mixed.high r21.y, r15.x, r21.y, r7.z
563[64250472_00123002] shrm r28.z, 2, r18.z, r4.z
564[66900020_401f603b] dp2acc.mixed.high r8.x, r14.w, r8.x, r7.w
565[6691003b_403a603b] dp2acc.mixed.high r14.w, r14.w, r8.z, r14.z
566[64210467_00123004] shrm r25.w, 4, r16.z, r4.z
567[64250473_00123004] shrm r28.w, 4, r18.z, r4.z
568[66ac8020_0020603c] dp2acc.mixed.low r8.x, r15.x, r22.y, r8.x
569[66ae803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r23.y, r14.w
570[64210442_00123006] shrm r16.z, 6, r16.z, r4.z
571[6425044a_00123006] shrm r18.z, 6, r18.z, r4.z
572[66ac8059_4020603c] dp2acc.mixed.high r22.y, r15.x, r22.y, r8.x
573[66ae803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r23.y, r14.w
574[c006005a_04c3c059] ldg.a.u32 r22.z, g[r3.w+(r11.x<<2)], 4
575[c006005e_04c2c05b] ldg.a.u32 r23.z, g[r2.w+(r11.y<<2)], 4
576[c006007a_04c2c05d] ldg.a.u32 r30.z, g[r2.w+(r11.z<<2)], 4
577[43900063_10200043] and.b r24.w, r16.w, c8.x
578[4390006f_1020004b] and.b r27.w, r18.w, c8.x
579[6421847e_00123002] shrm r31.z, 2, r16.w, r4.z
580[6425840a_00123002] shrm r2.z, 2, r18.w, r4.z
581[6421847f_00123004] shrm r31.w, 4, r16.w, r4.z
582[6425840d_00123004] shrm r3.y, 4, r18.w, r4.z
583[64238402_00123004] shrm r0.z, 4, r17.w, r4.z
584[64218443_00123006] shrm r16.w, 6, r16.w, r4.z
585[43900064_10200044] and.b r25.x, r17.x, c8.x
586[4390006a_10200048] and.b r26.z, r18.x, c8.x
587[64220413_00123002] shrm r4.w, 2, r17.x, r4.z
588[6425844b_00123006] shrm r18.w, 6, r18.w, r4.z
589[43900070_1020004c] and.b r28.x, r19.x, c8.x
590[64240415_00123002] shrm r5.y, 2, r18.x, r4.z
591[64220414_00123004] shrm r5.x, 4, r17.x, r4.z
592[64260417_00123002] shrm r5.w, 2, r19.x, r4.z
593[64240416_00123004] shrm r5.z, 4, r18.x, r4.z
594[64220444_00123006] shrm r17.x, 6, r17.x, r4.z
595[64260418_00123004] shrm r6.x, 4, r19.x, r4.z
596[64240448_00123006] shrm r18.x, 6, r18.x, r4.z
597[6426044c_00123006] shrm r19.x, 6, r19.x, r4.z
598[43900071_1020004d] and.b r28.y, r19.y, c8.x
599[6426841f_00123002] shrm r7.w, 2, r19.y, r4.z
600[43900065_10200045] and.b r25.y, r17.y, c8.x
601[4390006b_10200049] and.b r26.w, r18.y, c8.x
602[6422841b_00123002] shrm r6.w, 2, r17.y, r4.z
603[6424841d_00123002] shrm r7.y, 2, r18.y, r4.z
604[6422841c_00123004] shrm r7.x, 4, r17.y, r4.z
605[6424841e_00123004] shrm r7.z, 4, r18.y, r4.z
606[64228445_00123006] shrm r17.y, 6, r17.y, r4.z
607[64268420_00123004] shrm r8.x, 4, r19.y, r4.z
608[64248449_00123006] shrm r18.y, 6, r18.y, r4.z
609[6426844d_00123006] shrm r19.y, 6, r19.y, r4.z
610[76b40055_0055605e] (sy)dp2acc.mixed.low r21.y, r23.z, r26.x, r21.y
611[43900074_1020005a] and.b r29.x, r22.z, c8.x
612[200cc001_0000005e] mov.u32u32 r0.y, r23.z
613[66b10051_0051605e] dp2acc.mixed.low r20.y, r23.z, r24.z, r20.y
614[66b40068_4055605e] dp2acc.mixed.high r26.x, r23.z, r26.x, r21.y
615[66b70059_0059605e] dp2acc.mixed.low r22.y, r23.z, r27.z, r22.y
616[66ba003c_003c6001] dp2acc.mixed.low r15.x, r0.y, r29.x, r15.x
617[200cc001_0000005e] mov.u32u32 r0.y, r23.z
618[66b60068_0068605f] dp2acc.mixed.low r26.x, r23.w, r27.x, r26.x
619[200cc024_0000007b] mov.u32u32 r9.x, r30.w
620[66b10062_4051605e] dp2acc.mixed.high r24.z, r23.z, r24.z, r20.y
621[66b7006e_4059605e] dp2acc.mixed.high r27.z, r23.z, r27.z, r22.y
622[66b6006c_4068605f] dp2acc.mixed.high r27.x, r23.w, r27.x, r26.x
623[66ba005e_403c6001] dp2acc.mixed.high r23.z, r0.y, r29.x, r15.x
624[64238401_00123002] shrm r0.y, 2, r17.w, r4.z
625[66b30062_0062605f] dp2acc.mixed.low r24.z, r23.w, r25.z, r24.z
626[66b6806c_006c6060] dp2acc.mixed.low r27.x, r24.x, r27.y, r27.x
627[66b9006e_006e605f] dp2acc.mixed.low r27.z, r23.w, r28.z, r27.z
628[64238447_00123006] shrm r17.w, 6, r17.w, r4.z
629[66b30066_4062605f] dp2acc.mixed.high r25.z, r23.w, r25.z, r24.z
630[66b6806d_406c6060] dp2acc.mixed.high r27.y, r24.x, r27.y, r27.x
631[66b90072_406e605f] dp2acc.mixed.high r28.z, r23.w, r28.z, r27.z
632[642d0478_00123002] shrm r30.x, 2, r22.z, r4.z
633[66b38066_00666060] dp2acc.mixed.low r25.z, r24.x, r25.w, r25.z
634[66a3006d_006d6061] dp2acc.mixed.low r27.y, r24.y, r17.z, r27.y
635[66b98072_00726060] dp2acc.mixed.low r28.z, r24.x, r28.w, r28.z
636[66bc005e_005e605f] dp2acc.mixed.low r23.z, r23.w, r30.x, r23.z
637[66b38067_40666060] dp2acc.mixed.high r25.w, r24.x, r25.w, r25.z
638[66a30046_406d6061] dp2acc.mixed.high r17.z, r24.y, r17.z, r27.y
639[66b98073_40726060] dp2acc.mixed.high r28.w, r24.x, r28.w, r28.z
640[642d0479_00123004] shrm r30.y, 4, r22.z, r4.z
641[66a10067_00676061] dp2acc.mixed.low r25.w, r24.y, r16.z, r25.w
642[66b48046_0046607a] dp2acc.mixed.low r17.z, r30.z, r26.y, r17.z
643[66a50073_00736061] dp2acc.mixed.low r28.w, r24.y, r18.z, r28.w
644[66bc005f_405e605f] dp2acc.mixed.high r23.w, r23.w, r30.x, r23.z
645[66a10042_40676061] dp2acc.mixed.high r16.z, r24.y, r16.z, r25.w
646[66b48069_4046607a] dp2acc.mixed.high r26.y, r30.z, r26.y, r17.z
647[66a5004a_40736061] dp2acc.mixed.high r18.z, r24.y, r18.z, r28.w
648[66bc805f_005f6060] dp2acc.mixed.low r23.w, r24.x, r30.y, r23.w
649[66b18042_0042607a] dp2acc.mixed.low r16.z, r30.z, r24.w, r16.z
650[66808069_00696024] dp2acc.mixed.low r26.y, r9.x, r0.y, r26.y
651[200cc024_0000007b] mov.u32u32 r9.x, r30.w
652[66b7804a_004a607a] dp2acc.mixed.low r18.z, r30.z, r27.w, r18.z
653[66b18063_4042607a] dp2acc.mixed.high r24.w, r30.z, r24.w, r16.z
654[642d045a_00123006] shrm r22.z, 6, r22.z, r4.z
655[66808001_40696024] dp2acc.mixed.high r0.y, r9.x, r0.y, r26.y
656[c0060023_04c2c05f] ldg.a.u32 r8.w, g[r2.w+(r11.w<<2)], 4
657[c0060027_04c2c061] ldg.a.u32 r9.w, g[r2.w+(r12.x<<2)], 4
658[c006002b_04c3c063] ldg.a.u32 r10.w, g[r3.w+(r12.y<<2)], 4
659[00001000_00000000] (ss)nop
660[c006002f_04c3c065] ldg.a.u32 r11.w, g[r3.w+(r12.z<<2)], 4
661[c0060039_04c3c067] ldg.a.u32 r14.y, g[r3.w+(r12.w<<2)], 4
662[c006004e_04c3c069] ldg.a.u32 r19.z, g[r3.w+(r13.x<<2)], 4
663[c0060052_04c2c06b] ldg.a.u32 r20.z, g[r2.w+(r13.y<<2)], 4
664[66b7806f_404a607a] dp2acc.mixed.high r27.w, r30.z, r27.w, r18.z
665[66bf0063_0063607b] dp2acc.mixed.low r24.w, r30.w, r31.z, r24.w
666[66bc8060_405f6060] dp2acc.mixed.high r24.x, r24.x, r30.y, r23.w
667[66810001_0001607c] dp2acc.mixed.low r0.y, r31.x, r0.z, r0.y
668[6685006f_006f607b] dp2acc.mixed.low r27.w, r30.w, r2.z, r27.w
669[66bf007e_4063607b] dp2acc.mixed.high r31.z, r30.w, r31.z, r24.w
670[66ad0060_00606061] dp2acc.mixed.low r24.x, r24.y, r22.z, r24.x
671[66810002_4001607c] dp2acc.mixed.high r0.z, r31.x, r0.z, r0.y
672[6685000a_406f607b] dp2acc.mixed.high r2.z, r30.w, r2.z, r27.w
673[66bf807e_007e607c] dp2acc.mixed.low r31.z, r31.x, r31.w, r31.z
674[43900075_1020005b] and.b r29.y, r22.w, c8.x
675[66a38002_0002607d] dp2acc.mixed.low r0.z, r31.y, r17.w, r0.z
676[6686800a_000a607c] dp2acc.mixed.low r2.z, r31.x, r3.y, r2.z
677[66bf807f_407e607c] dp2acc.mixed.high r31.w, r31.x, r31.w, r31.z
678[66ad0061_40606061] dp2acc.mixed.high r24.y, r24.y, r22.z, r24.x
679[66a38047_4002607d] dp2acc.mixed.high r17.w, r31.y, r17.w, r0.z
680[6686800d_400a607c] dp2acc.mixed.high r3.y, r31.x, r3.y, r2.z
681[200cc00a_0000007d] mov.u32u32 r2.z, r31.y
682[200cc002_0000007d] mov.u32u32 r0.z, r31.y
683[66ba8061_0061607a] dp2acc.mixed.low r24.y, r30.z, r29.y, r24.y
684[642d840e_00123002] shrm r3.z, 2, r22.w, r4.z
685[66a1807f_007f600a] dp2acc.mixed.low r31.w, r2.z, r16.w, r31.w
686[200cc00a_0000007d] mov.u32u32 r2.z, r31.y
687[66a5800d_000d6002] dp2acc.mixed.low r3.y, r0.z, r18.w, r3.y
688[200cc002_0000007d] mov.u32u32 r0.z, r31.y
689[66ba807a_4061607a] dp2acc.mixed.high r30.z, r30.z, r29.y, r24.y
690[66a18043_407f600a] dp2acc.mixed.high r16.w, r2.z, r16.w, r31.w
691[642d8411_00123004] shrm r4.y, 4, r22.w, r4.z
692[66a5804b_400d6002] dp2acc.mixed.high r18.w, r0.z, r18.w, r3.y
693[6687007a_007a607b] dp2acc.mixed.low r30.z, r30.w, r3.z, r30.z
694[642d845b_00123006] shrm r22.w, 6, r22.w, r4.z
695[43900076_1020005c] and.b r29.z, r23.x, c8.x
696[642e0419_00123002] shrm r6.y, 2, r23.x, r4.z
697[6687007b_407a607b] dp2acc.mixed.high r30.w, r30.w, r3.z, r30.z
698[642e041a_00123004] shrm r6.z, 4, r23.x, r4.z
699[642e045c_00123006] shrm r23.x, 6, r23.x, r4.z
700[43900077_1020005d] and.b r29.w, r23.y, c8.x
701[6688807b_007b607c] dp2acc.mixed.low r30.w, r31.x, r4.y, r30.w
702[642e8421_00123002] shrm r8.y, 2, r23.y, r4.z
703[642e8422_00123004] shrm r8.z, 4, r23.y, r4.z
704[642e845d_00123006] shrm r23.y, 6, r23.y, r4.z
705[6688887c_407be07c] (nop3) dp2acc.mixed.high r31.x, r31.x, r4.y, r30.w
706[66ad887c_007ce07d] (nop3) dp2acc.mixed.low r31.x, r31.y, r22.w, r31.x
707[66ad807d_407c607d] dp2acc.mixed.high r31.y, r31.y, r22.w, r31.x
708[76b20043_00436023] (sy)dp2acc.mixed.low r16.w, r8.w, r25.x, r16.w
709[66b50047_00476023] dp2acc.mixed.low r17.w, r8.w, r26.z, r17.w
710[66b8004b_004b6023] dp2acc.mixed.low r18.w, r8.w, r28.x, r18.w
711[200cc001_00000026] mov.u32u32 r0.y, r9.z
712[66b20064_40436023] dp2acc.mixed.high r25.x, r8.w, r25.x, r16.w
713[66b5006a_40476023] dp2acc.mixed.high r26.z, r8.w, r26.z, r17.w
714[66b80070_404b6023] dp2acc.mixed.high r28.x, r8.w, r28.x, r18.w
715[66bb007d_007d6023] dp2acc.mixed.low r31.y, r8.w, r29.z, r31.y
716[66898064_00646024] dp2acc.mixed.low r25.x, r9.x, r4.w, r25.x
717[668a806a_006a6024] dp2acc.mixed.low r26.z, r9.x, r5.y, r26.z
718[668b8070_00706024] dp2acc.mixed.low r28.x, r9.x, r5.w, r28.x
719[66bb0023_407d6023] dp2acc.mixed.high r8.w, r8.w, r29.z, r31.y
720[66898013_40646024] dp2acc.mixed.high r4.w, r9.x, r4.w, r25.x
721[668a8015_406a6024] dp2acc.mixed.high r5.y, r9.x, r5.y, r26.z
722[668b8017_40706024] dp2acc.mixed.high r5.w, r9.x, r5.w, r28.x
723[668c8023_00236024] dp2acc.mixed.low r8.w, r9.x, r6.y, r8.w
724[668a0013_00136025] dp2acc.mixed.low r4.w, r9.y, r5.x, r4.w
725[668b0015_00156025] dp2acc.mixed.low r5.y, r9.y, r5.z, r5.y
726[668c0017_00176025] dp2acc.mixed.low r5.w, r9.y, r6.x, r5.w
727[668c8024_40236024] dp2acc.mixed.high r9.x, r9.x, r6.y, r8.w
728[668a0014_40136025] dp2acc.mixed.high r5.x, r9.y, r5.x, r4.w
729[668b0016_40156025] dp2acc.mixed.high r5.z, r9.y, r5.z, r5.y
730[668c0018_40176025] dp2acc.mixed.high r6.x, r9.y, r6.x, r5.w
731[668d0024_00246025] dp2acc.mixed.low r9.x, r9.y, r6.z, r9.x
732[66a20014_00146001] dp2acc.mixed.low r5.x, r0.y, r17.x, r5.x
733[200cc001_00000026] mov.u32u32 r0.y, r9.z
734[43900056_1020002b] and.b r21.z, r10.w, c8.x
735[668d0025_40246025] dp2acc.mixed.high r9.y, r9.y, r6.z, r9.x
736[6415845a_00123002] shrm r22.z, 2, r10.w, r4.z
737[66a20044_40146001] dp2acc.mixed.high r17.x, r0.y, r17.x, r5.x
738[200cc001_00000026] mov.u32u32 r0.y, r9.z
739[66ae0025_00256026] dp2acc.mixed.low r9.y, r9.z, r23.x, r9.y
740[43900062_10200039] and.b r24.z, r14.y, c8.x
741[66b28044_00446027] dp2acc.mixed.low r17.x, r9.w, r25.y, r17.x
742[66a40016_00166001] dp2acc.mixed.low r5.z, r0.y, r18.x, r5.z
743[200cc001_00000026] mov.u32u32 r0.y, r9.z
744[64178460_00123002] shrm r24.x, 2, r11.w, r4.z
745[66b28065_40446027] dp2acc.mixed.high r25.y, r9.w, r25.y, r17.x
746[6415845b_00123004] shrm r22.w, 4, r10.w, r4.z
747[66a40048_40166001] dp2acc.mixed.high r18.x, r0.y, r18.x, r5.z
748[200cc001_00000026] mov.u32u32 r0.y, r9.z
749[668d8065_00656028] dp2acc.mixed.low r25.y, r10.x, r6.w, r25.y
750[641c8466_00123002] shrm r25.z, 2, r14.y, r4.z
751[66b58048_00486027] dp2acc.mixed.low r18.x, r9.w, r26.w, r18.x
752[66a60018_00186001] dp2acc.mixed.low r6.x, r0.y, r19.x, r6.x
753[200cc001_00000026] mov.u32u32 r0.y, r9.z
754[668d801b_40656028] dp2acc.mixed.high r6.w, r10.x, r6.w, r25.y
755[66b5806b_40486027] dp2acc.mixed.high r26.w, r9.w, r26.w, r18.x
756[66ae0026_40256026] dp2acc.mixed.high r9.z, r9.z, r23.x, r9.y
757[66a6004c_40186001] dp2acc.mixed.high r19.x, r0.y, r19.x, r6.x
758[668e001b_001b6029] dp2acc.mixed.low r6.w, r10.y, r7.x, r6.w
759[668e806b_006b6028] dp2acc.mixed.low r26.w, r10.x, r7.y, r26.w
760[4390005c_1020002f] and.b r23.x, r11.w, c8.x
761[66b8804c_004c6027] dp2acc.mixed.low r19.x, r9.w, r28.y, r19.x
762[668e001c_401b6029] dp2acc.mixed.high r7.x, r10.y, r7.x, r6.w
763[668e801d_406b6028] dp2acc.mixed.high r7.y, r10.x, r7.y, r26.w
764[66bb8026_00266027] dp2acc.mixed.low r9.z, r9.w, r29.w, r9.z
765[66b88071_404c6027] dp2acc.mixed.high r28.y, r9.w, r28.y, r19.x
766[66a2801c_001c602a] dp2acc.mixed.low r7.x, r10.z, r17.y, r7.x
767[668f001d_001d6029] dp2acc.mixed.low r7.y, r10.y, r7.z, r7.y
768[66bb8027_40266027] dp2acc.mixed.high r9.w, r9.w, r29.w, r9.z
769[668f8071_00716028] dp2acc.mixed.low r28.y, r10.x, r7.w, r28.y
770[66a28045_401c602a] dp2acc.mixed.high r17.y, r10.z, r17.y, r7.x
771[668f001e_401d6029] dp2acc.mixed.high r7.z, r10.y, r7.z, r7.y
772[66908027_00276028] dp2acc.mixed.low r9.w, r10.x, r8.y, r9.w
773[668f801f_40716028] dp2acc.mixed.high r7.w, r10.x, r7.w, r28.y
774[c006006e_04c2c06d] ldg.a.u32 r27.z, g[r2.w+(r13.z<<2)], 4
775[c0060015_04c2c06f] ldg.a.u32 r5.y, g[r2.w+(r13.w<<2)], 4
776[66ab0045_00456052] dp2acc.mixed.low r17.y, r20.z, r21.z, r17.y
777[66a4801e_001e602a] dp2acc.mixed.low r7.z, r10.z, r18.y, r7.z
778[64178461_00123004] shrm r24.y, 4, r11.w, r4.z
779[6690001f_001f6029] dp2acc.mixed.low r7.w, r10.y, r8.x, r7.w
780[66ab0056_40456052] dp2acc.mixed.high r21.z, r20.z, r21.z, r17.y
781[66a48049_401e602a] dp2acc.mixed.high r18.y, r10.z, r18.y, r7.z
782[200cc002_00000055] mov.u32u32 r0.z, r21.y
783[66900020_401f6029] dp2acc.mixed.high r8.x, r10.y, r8.x, r7.w
784[66ad0056_00566053] dp2acc.mixed.low r21.z, r20.w, r22.z, r21.z
785[66ae0049_00496052] dp2acc.mixed.low r18.y, r20.z, r23.x, r18.y
786[6415842b_00123006] shrm r10.w, 6, r10.w, r4.z
787[66a68020_0020602a] dp2acc.mixed.low r8.x, r10.z, r19.y, r8.x
788[66ad005a_40566053] dp2acc.mixed.high r22.z, r20.w, r22.z, r21.z
789[66ae005c_40496052] dp2acc.mixed.high r23.x, r20.z, r23.x, r18.y
790[66908028_40276028] dp2acc.mixed.high r10.x, r10.x, r8.y, r9.w
791[66a6804d_4020602a] dp2acc.mixed.high r19.y, r10.z, r19.y, r8.x
792[66ad805a_005a6054] dp2acc.mixed.low r22.z, r21.x, r22.w, r22.z
793[66b0005c_005c6053] dp2acc.mixed.low r23.x, r20.w, r24.x, r23.x
794[66910028_00286029] dp2acc.mixed.low r10.x, r10.y, r8.z, r10.x
795[66b1004d_004d6052] dp2acc.mixed.low r19.y, r20.z, r24.z, r19.y
796[66ad805b_405a6054] dp2acc.mixed.high r22.w, r21.x, r22.w, r22.z
797[66b00060_405c6053] dp2acc.mixed.high r24.x, r20.w, r24.x, r23.x
798[43900057_1020002c] and.b r21.w, r11.x, c8.x
799[66b10062_404d6052] dp2acc.mixed.high r24.z, r20.z, r24.z, r19.y
800[6695805b_005b6002] dp2acc.mixed.low r22.w, r0.z, r10.w, r22.w
801[66b08060_00606054] dp2acc.mixed.low r24.x, r21.x, r24.y, r24.x
802[200cc002_00000055] mov.u32u32 r0.z, r21.y
803[66b30062_00626053] dp2acc.mixed.low r24.z, r20.w, r25.z, r24.z
804[641c8467_00123004] shrm r25.w, 4, r14.y, r4.z
805[6417842f_00123006] shrm r11.w, 6, r11.w, r4.z
806[66910029_40286029] dp2acc.mixed.high r10.y, r10.y, r8.z, r10.x
807[66b08061_40606054] dp2acc.mixed.high r24.y, r21.x, r24.y, r24.x
808[6695802b_405b6002] dp2acc.mixed.high r10.w, r0.z, r10.w, r22.w
809[66b30066_40626053] dp2acc.mixed.high r25.z, r20.w, r25.z, r24.z
810[200cc002_00000055] mov.u32u32 r0.z, r21.y
811[66ae8029_0029602a] dp2acc.mixed.low r10.y, r10.z, r23.y, r10.y
812[64160472_00123002] shrm r28.z, 2, r11.x, r4.z
813[66b38066_00666054] dp2acc.mixed.low r25.z, r21.x, r25.w, r25.z
814[66978061_00616002] dp2acc.mixed.low r24.y, r0.z, r11.w, r24.y
815[200cc002_00000055] mov.u32u32 r0.z, r21.y
816[641c8439_00123006] shrm r14.y, 6, r14.y, r4.z
817[66ae802a_4029602a] dp2acc.mixed.high r10.z, r10.z, r23.y, r10.y
818[66b38067_40666054] dp2acc.mixed.high r25.w, r21.x, r25.w, r25.z
819[6697802f_40616002] dp2acc.mixed.high r11.w, r0.z, r11.w, r24.y
820[4390005d_10200030] and.b r23.y, r12.x, c8.x
821[200cc002_00000055] mov.u32u32 r0.z, r21.y
822[64160473_00123004] shrm r28.w, 4, r11.x, r4.z
823[64180474_00123002] shrm r29.x, 2, r12.x, r4.z
824[43900063_1020003a] and.b r24.w, r14.z, c8.x
825[669c8067_00676002] dp2acc.mixed.low r25.w, r0.z, r14.y, r25.w
826[200cc002_00000055] mov.u32u32 r0.z, r21.y
827[64180475_00123004] shrm r29.y, 4, r12.x, r4.z
828[641d0476_00123002] shrm r29.z, 2, r14.z, r4.z
829[6416042c_00123006] shrm r11.x, 6, r11.x, r4.z
830[669c8039_40676002] dp2acc.mixed.high r14.y, r0.z, r14.y, r25.w
831[43900058_1020002d] and.b r22.x, r11.y, c8.x
832[641d0477_00123004] shrm r29.w, 4, r14.z, r4.z
833[64180430_00123006] shrm r12.x, 6, r12.x, r4.z
834[4390005e_10200031] and.b r23.z, r12.y, c8.x
835[6416847a_00123002] shrm r30.z, 2, r11.y, r4.z
836[641d043a_00123006] shrm r14.z, 6, r14.z, r4.z
837[6418847c_00123002] shrm r31.x, 2, r12.y, r4.z
838[43900064_1020003b] and.b r25.x, r14.w, c8.x
839[641d847e_00123002] shrm r31.z, 2, r14.w, r4.z
840[43900068_1020004e] and.b r26.x, r19.z, c8.x
841[200cc001_00000052] mov.u32u32 r0.y, r20.z
842[6427046c_00123002] shrm r27.x, 2, r19.z, r4.z
843[6427046d_00123004] shrm r27.y, 4, r19.z, r4.z
844[6427044e_00123006] shrm r19.z, 6, r19.z, r4.z
845[66b4002a_002a6001] dp2acc.mixed.low r10.z, r0.y, r26.x, r10.z
846[200cc001_00000052] mov.u32u32 r0.y, r20.z
847[43900069_1020004f] and.b r26.y, r19.w, c8.x
848[64278478_00123002] shrm r30.x, 2, r19.w, r4.z
849[64278479_00123004] shrm r30.y, 4, r19.w, r4.z
850[66b40052_402a6001] dp2acc.mixed.high r20.z, r0.y, r26.x, r10.z
851[6427844f_00123006] shrm r19.w, 6, r19.w, r4.z
852[4390006a_10200050] and.b r26.z, r20.x, c8.x
853[6416847b_00123004] shrm r30.w, 4, r11.y, r4.z
854[66b60052_00526053] dp2acc.mixed.low r20.z, r20.w, r27.x, r20.z
855[64280401_00123002] shrm r0.y, 2, r20.x, r4.z
856[641d847f_00123004] shrm r31.w, 4, r14.w, r4.z
857[6418847d_00123004] shrm r31.y, 4, r12.y, r4.z
858[66b60053_40526053] dp2acc.mixed.high r20.w, r20.w, r27.x, r20.z
859[64280402_00123004] shrm r0.z, 4, r20.x, r4.z
860[6416842d_00123006] shrm r11.y, 6, r11.y, r4.z
861[43900059_1020002e] and.b r22.y, r11.z, c8.x
862[66b68053_00536054] dp2acc.mixed.low r20.w, r21.x, r27.y, r20.w
863[64188431_00123006] shrm r12.y, 6, r12.y, r4.z
864[76ab802b_002b606e] (sy)dp2acc.mixed.low r10.w, r27.z, r21.w, r10.w
865[66ae802f_002f606e] dp2acc.mixed.low r11.w, r27.z, r23.y, r11.w
866[66b18039_0039606e] dp2acc.mixed.low r14.y, r27.z, r24.w, r14.y
867[200cc019_00000016] mov.u32u32 r6.y, r5.z
868[66ab8057_402b606e] dp2acc.mixed.high r21.w, r27.z, r21.w, r10.w
869[66ae805d_402f606e] dp2acc.mixed.high r23.y, r27.z, r23.y, r11.w
870[66b18063_4039606e] dp2acc.mixed.high r24.w, r27.z, r24.w, r14.y
871[66b68054_40536054] dp2acc.mixed.high r21.x, r21.x, r27.y, r20.w
872[66b90057_0057606f] dp2acc.mixed.low r21.w, r27.w, r28.z, r21.w
873[66ba005d_005d606f] dp2acc.mixed.low r23.y, r27.w, r29.x, r23.y
874[66bb0063_0063606f] dp2acc.mixed.low r24.w, r27.w, r29.z, r24.w
875[66a70054_00546055] dp2acc.mixed.low r21.x, r21.y, r19.z, r21.x
876[66b90072_4057606f] dp2acc.mixed.high r28.z, r27.w, r28.z, r21.w
877[66ba0074_405d606f] dp2acc.mixed.high r29.x, r27.w, r29.x, r23.y
878[66bb0076_4063606f] dp2acc.mixed.high r29.z, r27.w, r29.z, r24.w
879[66a70055_40546055] dp2acc.mixed.high r21.y, r21.y, r19.z, r21.x
880[66b98072_00726070] dp2acc.mixed.low r28.z, r28.x, r28.w, r28.z
881[66ba8074_00746070] dp2acc.mixed.low r29.x, r28.x, r29.y, r29.x
882[66bb8076_00766070] dp2acc.mixed.low r29.z, r28.x, r29.w, r29.z
883[66b48055_0055606e] dp2acc.mixed.low r21.y, r27.z, r26.y, r21.y
884[66b98073_40726070] dp2acc.mixed.high r28.w, r28.x, r28.w, r28.z
885[66ba8075_40746070] dp2acc.mixed.high r29.y, r28.x, r29.y, r29.x
886[66bb8077_40766070] dp2acc.mixed.high r29.w, r28.x, r29.w, r29.z
887[66b4806e_4055606e] dp2acc.mixed.high r27.z, r27.z, r26.y, r21.y
888[66960073_00736071] dp2acc.mixed.low r28.w, r28.y, r11.x, r28.w
889[66980075_00756071] dp2acc.mixed.low r29.y, r28.y, r12.x, r29.y
890[669d0077_00776071] dp2acc.mixed.low r29.w, r28.y, r14.z, r29.w
891[66bc006e_006e606f] dp2acc.mixed.low r27.z, r27.w, r30.x, r27.z
892[6696002c_40736071] dp2acc.mixed.high r11.x, r28.y, r11.x, r28.w
893[66980030_40756071] dp2acc.mixed.high r12.x, r28.y, r12.x, r29.y
894[669d003a_40776071] dp2acc.mixed.high r14.z, r28.y, r14.z, r29.w
895[66bc006f_406e606f] dp2acc.mixed.high r27.w, r27.w, r30.x, r27.z
896[66ac002c_002c6015] dp2acc.mixed.low r11.x, r5.y, r22.x, r11.x
897[66af0030_00306015] dp2acc.mixed.low r12.x, r5.y, r23.z, r12.x
898[66b2003a_003a6015] dp2acc.mixed.low r14.z, r5.y, r25.x, r14.z
899[66bc806f_006f6070] dp2acc.mixed.low r27.w, r28.x, r30.y, r27.w
900[66ac0058_402c6015] dp2acc.mixed.high r22.x, r5.y, r22.x, r11.x
901[66af005e_40306015] dp2acc.mixed.high r23.z, r5.y, r23.z, r12.x
902[66b20064_403a6015] dp2acc.mixed.high r25.x, r5.y, r25.x, r14.z
903[66bc8070_406f6070] dp2acc.mixed.high r28.x, r28.x, r30.y, r27.w
904[66bd0058_00586019] dp2acc.mixed.low r22.x, r6.y, r30.z, r22.x
905[200cc019_00000016] mov.u32u32 r6.y, r5.z
906[4390005f_10200032] and.b r23.w, r12.z, c8.x
907[66a78070_00706071] dp2acc.mixed.low r28.x, r28.y, r19.w, r28.x
908[641d843b_00123006] shrm r14.w, 6, r14.w, r4.z
909[66bd007a_40586019] dp2acc.mixed.high r30.z, r6.y, r30.z, r22.x
910[200cc019_00000016] mov.u32u32 r6.y, r5.z
911[66a78071_40706071] dp2acc.mixed.high r28.y, r28.y, r19.w, r28.x
912[64280450_00123006] shrm r20.x, 6, r20.x, r4.z
913[66bd807a_007a6017] dp2acc.mixed.low r30.z, r5.w, r30.w, r30.z
914[66be005e_005e6019] dp2acc.mixed.low r23.z, r6.y, r31.x, r23.z
915[200cc019_00000016] mov.u32u32 r6.y, r5.z
916[66b50071_00716015] dp2acc.mixed.low r28.y, r5.y, r26.z, r28.y
917[66bd807b_407a6017] dp2acc.mixed.high r30.w, r5.w, r30.w, r30.z
918[43900065_1020003c] and.b r25.y, r15.x, c8.x
919[66be007c_405e6019] dp2acc.mixed.high r31.x, r6.y, r31.x, r23.z
920[200cc019_00000016] mov.u32u32 r6.y, r5.z
921[66b50015_40716015] dp2acc.mixed.high r5.y, r5.y, r26.z, r28.y
922[6696807b_007b6018] dp2acc.mixed.low r30.w, r6.x, r11.y, r30.w
923[66be807c_007c6017] dp2acc.mixed.low r31.x, r5.w, r31.y, r31.x
924[66bf0064_00646019] dp2acc.mixed.low r25.x, r6.y, r31.z, r25.x
925[200cc019_00000016] mov.u32u32 r6.y, r5.z
926[66808015_00156016] dp2acc.mixed.low r5.y, r5.z, r0.y, r5.y
927[6696802d_407b6018] dp2acc.mixed.high r11.y, r6.x, r11.y, r30.w
928[66be807d_407c6017] dp2acc.mixed.high r31.y, r5.w, r31.y, r31.x
929[66bf007e_40646019] dp2acc.mixed.high r31.z, r6.y, r31.z, r25.x
930[c0060019_04c2c071] ldg.a.u32 r6.y, g[r2.w+(r14.x<<2)], 4
931[66808016_40156016] dp2acc.mixed.high r5.z, r5.z, r0.y, r5.y
932[4390006b_10200051] and.b r26.w, r20.y, c8.x
933[6698807d_007d6018] dp2acc.mixed.low r31.y, r6.x, r12.y, r31.y
934[66bf807e_007e6017] dp2acc.mixed.low r31.z, r5.w, r31.w, r31.z
935[66810016_00166017] dp2acc.mixed.low r5.z, r5.w, r0.z, r5.z
936[641e0410_00123002] shrm r4.x, 2, r15.x, r4.z
937[66988031_407d6018] dp2acc.mixed.high r12.y, r6.x, r12.y, r31.y
938[66bf807f_407e6017] dp2acc.mixed.high r31.w, r5.w, r31.w, r31.z
939[66810017_40166017] dp2acc.mixed.high r5.w, r5.w, r0.z, r5.z
940[6417040a_00123002] shrm r2.z, 2, r11.z, r4.z
941[6419040e_00123002] shrm r3.z, 2, r12.z, r4.z
942[669d807f_007f6018] dp2acc.mixed.low r31.w, r6.x, r14.w, r31.w
943[66a80017_00176018] dp2acc.mixed.low r5.w, r6.x, r20.x, r5.w
944[64288413_00123002] shrm r4.w, 2, r20.y, r4.z
945[6419040f_00123004] shrm r3.w, 4, r12.z, r4.z
946[669d803b_407f6018] dp2acc.mixed.high r14.w, r6.x, r14.w, r31.w
947[66a80018_40176018] dp2acc.mixed.high r6.x, r6.x, r20.x, r5.w
948[6417040d_00123004] shrm r3.y, 4, r11.z, r4.z
949[641e0411_00123004] shrm r4.y, 4, r15.x, r4.z
950[64288414_00123004] shrm r5.x, 4, r20.y, r4.z
951[64190432_00123006] shrm r12.z, 6, r12.z, r4.z
952[6417042e_00123006] shrm r11.z, 6, r11.z, r4.z
953[641e043c_00123006] shrm r15.x, 6, r15.x, r4.z
954[64288451_00123006] shrm r20.y, 6, r20.y, r4.z
955[300cc002_00000019] (sy)mov.u32u32 r0.z, r6.y
956[66b58018_0018e019] (nop2) dp2acc.mixed.low r6.x, r6.y, r26.w, r6.x
957[66ac802d_002d6002] dp2acc.mixed.low r11.y, r0.z, r22.y, r11.y
958[200cc002_00000019] mov.u32u32 r0.z, r6.y
959[00000200_00000000] (rpt2)nop
960[66ac8059_402d6002] dp2acc.mixed.high r22.y, r0.z, r22.y, r11.y
961[200cc002_00000019] mov.u32u32 r0.z, r6.y
962[00000100_00000000] (rpt1)nop
963[66850059_0059601a] dp2acc.mixed.low r22.y, r6.z, r2.z, r22.y
964[66af8031_00316002] dp2acc.mixed.low r12.y, r0.z, r23.w, r12.y
965[200cc002_00000019] mov.u32u32 r0.z, r6.y
966[00000000_00000000] nop
967[6685080a_4059601a] (nop1) dp2acc.mixed.high r2.z, r6.z, r2.z, r22.y
968[66af805f_40316002] dp2acc.mixed.high r23.w, r0.z, r23.w, r12.y
969[200cc002_00000019] mov.u32u32 r0.z, r6.y
970[6686880a_000a601b] (nop1) dp2acc.mixed.low r2.z, r6.w, r3.y, r2.z
971[6687005f_005f601a] dp2acc.mixed.low r23.w, r6.z, r3.z, r23.w
972[66b2803b_003b6002] dp2acc.mixed.low r14.w, r0.z, r25.y, r14.w
973[200cc002_00000019] mov.u32u32 r0.z, r6.y
974[66b58019_40186019] dp2acc.mixed.high r6.y, r6.y, r26.w, r6.x
975[6687000e_405f601a] dp2acc.mixed.high r3.z, r6.z, r3.z, r23.w
976[6686800d_400a601b] dp2acc.mixed.high r3.y, r6.w, r3.y, r2.z
977[66b28065_403b6002] dp2acc.mixed.high r25.y, r0.z, r25.y, r14.w
978[66898019_0019601a] dp2acc.mixed.low r6.y, r6.z, r4.w, r6.y
979[6687800e_000e601b] dp2acc.mixed.low r3.z, r6.w, r3.w, r3.z
980[6697000d_000d601c] dp2acc.mixed.low r3.y, r7.x, r11.z, r3.y
981[66880865_0065601a] (nop1) dp2acc.mixed.low r25.y, r6.z, r4.x, r25.y
982[6687800f_400e601b] dp2acc.mixed.high r3.w, r6.w, r3.w, r3.z
983[6697002e_400d601c] dp2acc.mixed.high r11.z, r7.x, r11.z, r3.y
984[66880010_4065601a] dp2acc.mixed.high r4.x, r6.z, r4.x, r25.y
985[6689801a_4019601a] dp2acc.mixed.high r6.z, r6.z, r4.w, r6.y
986[6699000f_000f601c] dp2acc.mixed.low r3.w, r7.x, r12.z, r3.w
987[4250002e_00d8002e] sub.u r11.z, r11.z, r54.x
988[66888010_0010601b] dp2acc.mixed.low r4.x, r6.w, r4.y, r4.x
989[668a001a_001a601b] dp2acc.mixed.low r6.z, r6.w, r5.x, r6.z
990[66990032_400f601c] dp2acc.mixed.high r12.z, r7.x, r12.z, r3.w
991[2014402e_0000002e] cov.s32f32 r11.z, r11.z
992[66888011_4010601b] dp2acc.mixed.high r4.y, r6.w, r4.y, r4.x
993[668a001b_401a601b] dp2acc.mixed.high r6.w, r6.w, r5.x, r6.z
994[42500032_00d80032] sub.u r12.z, r12.z, r54.x
995[639f0009_0009002e] mad.f32 r2.y, r11.z, r15.z, r2.y
996[669e0011_0011601c] dp2acc.mixed.low r4.y, r7.x, r15.x, r4.y
997[66a8801b_001b601c] dp2acc.mixed.low r6.w, r7.x, r20.y, r6.w
998[20144032_00000032] cov.s32f32 r12.z, r12.z
999[00000000_00000000] nop
1000[669e003c_4011601c] dp2acc.mixed.high r15.x, r7.x, r15.x, r4.y
1001[66a8801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r20.y, r6.w
1002[639f8808_00080032] (nop1) mad.f32 r2.x, r12.z, r15.w, r2.x
1003[4250003c_00d8003c] sub.u r15.x, r15.x, r54.x
1004[4258001c_00d8001c] (nop2) sub.u r7.x, r7.x, r54.x
1005[2014403c_0000003c] cov.s32f32 r15.x, r15.x
1006[2014401c_0000001c] cov.s32f32 r7.x, r7.x
1007[00000100_00000000] (rpt1)nop
1008[63a00007_0007003c] mad.f32 r1.w, r15.x, r16.x, r1.w
1009[63a08006_0006001c] mad.f32 r1.z, r7.x, r16.y, r1.z
1010[01000000_fffffc22] jump #l20
1011[202cc01d_00000006] l1011:
1011[202cc01d_00000006] mov.u32u32 r7.y, c1.z
1012[202cc01e_00000007] mov.u32u32 r7.z, c1.w
1013[4210001f_20010005] add.u r7.w, r1.y, 1
1014[42100020_20020005] add.u r8.x, r1.y, 2
1015[42100805_20030005] (nop1) add.u r1.y, r1.y, 3
1016[429008f8_100a001f] (nop1) cmps.u.lt p0.x, r7.w, c2.z
1017[c0d63b00_01802012] stg.a.u32 g[r7.y+(r0.x<<4)], r2.y, 1
1018[00000400_00000000] (rpt4)nop
1019[06820000_00000000] predt
1020[202cc021_00000006] mov.u32u32 r8.y, c1.z
1021[202cc022_00000007] mov.u32u32 r8.z, c1.w
1022[00000500_00000000] (rpt5)nop
1023[c0d64300_01802210] stg.a.u32 g[r8.y+(((r0.x<<2)+1)<<2)], r2.x, 1
1024[07820000_00000000] prede
1025[00000600_00000000] (rpt6)nop
1026[429808f8_100a0020] (nop3) cmps.u.lt p0.x, r8.x, c2.z
1027[00000200_00000000] (rpt2)nop
1028[06820000_00000000] predt
1029[202cc023_00000006] mov.u32u32 r8.w, c1.z
1030[202cc024_00000007] mov.u32u32 r9.x, c1.w
1031[00000500_00000000] (rpt5)nop
1032[c0d64700_0180240e] stg.a.u32 g[r8.w+(((r0.x<<2)+2)<<2)], r1.w, 1
1033[07820000_00000000] prede
1034[00000600_00000000] (rpt6)nop
1035[429808f8_100a0005] (nop3) cmps.u.lt p0.x, r1.y, c2.z
1036[00000200_00000000] (rpt2)nop
1037[06820000_00000000] predt
1038[202cc025_00000006] mov.u32u32 r9.y, c1.z
1039[202cc026_00000007] mov.u32u32 r9.z, c1.w
1040[00000500_00000000] (rpt5)nop
1041[c0d64b00_0180260c] stg.a.u32 g[r9.y+(((r0.x<<2)+3)<<2)], r1.z, 1
1042[07820000_00000000] prede
1043[08000600_00000000] l1043:
1043[08000600_00000000] (jp)(rpt6)nop
1044[03000000_00000000] end
1045[00000000_00000000] nop
1046[00000000_00000000] nop
1047[00000000_00000000] nop
1048[00000000_00000000] nop
1049[00000000_00000000] nop
1050[00000000_00000000] nop
1051[00000000_00000000] nop
1052[00000000_00000000] nop
1053[00000000_00000000] nop
1054[00000000_00000000] nop
1055[00000000_00000000] nop
