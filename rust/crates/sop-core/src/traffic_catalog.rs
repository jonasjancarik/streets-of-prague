// Generated from actual source by scripts/rust-reference-traffic.mjs.
const BODIES:&[Body]=&[
Body{kind:"hatch",traffic:4.,class:Some(FourWheelClass::Hatch),paints:&["#e8e6e1","#bfc3c7","#8d9398","#2c2f33","#1d2a44","#7a1f1f","#b33a2c","#2f5140","#5b6d7c","#d9d2c0","#3f4a5a","#9a7b4f"],variants:&[("Schade|Vima|1.2",0.16),("Nordwerk|Vento|1.6",0.1),("Schade|Tavo|1.2 T",0.1),("Schade|Alva|1.0 T",0.08),("Rivière|Sora|1.5 D",0.08),("Prairie|Dova|1.0 T",0.08),("Hanbit|Dalia|1.4",0.08),("Dalmaji|Kuro|1.6 D",0.07),("Lyonel|Vell|1.2 T",0.06),("Sakura|Mika|1.5 Hybrid",0.05),("Blitzen|Kovi|1.2",0.05),("Schade|Nuvo|1.0",0.04),("Nordwerk|Brisa|1.0 T",0.05)]},
Body{kind:"sedan",traffic:4.,class:Some(FourWheelClass::Sedan),paints:&["#e8e6e1","#bfc3c7","#8d9398","#2c2f33","#1d2a44","#7a1f1f","#b33a2c","#2f5140","#5b6d7c","#d9d2c0","#3f4a5a","#9a7b4f"],variants:&[("Schade|Avanta|1.9 D",0.14),("Schade|Avanta|2.0 D",0.1),("Schade|Avanta|1.4 T",0.1),("Schade|Regia|2.0 T",0.08),("Nordwerk|Corvan|2.0 D",0.08),("Lumen|Kora|2.0 D",0.07),("Kronberg|Tarn|2.0 D",0.07),("Aurum|Solen|2.2 D",0.05),("Kaze|Aiko|2.0",0.05),("Sakura|Hana|1.8 Hybrid",0.05),("Norrland|Skarn|2.0 D",0.04),("Hanbit|Seon|1.6",0.04),("Voltar|Axion|Elektro",0.05),("Schade|Tavo Wide|1.6 D",0.04)]},
Body{kind:"coupe",traffic:0.26,class:None,paints:&[],variants:&[]},
Body{kind:"estate",traffic:2.,class:None,paints:&[],variants:&[]},
Body{kind:"suv",traffic:3.,class:Some(FourWheelClass::Suv),paints:&["#e8e6e1","#bfc3c7","#8d9398","#2c2f33","#1d2a44","#7a1f1f","#b33a2c","#2f5140","#5b6d7c","#d9d2c0","#3f4a5a","#9a7b4f"],variants:&[("Schade|Ionia|Elektro 80 kWh",0.1),("Voltar|Axion X|Elektro",0.06),("Schade|Torra|2.0 D",0.12),("Schade|Vexa|1.5 T",0.12),("Schade|Kiro|1.0 T",0.09),("Nordwerk|Tavira|2.0 D",0.08),("Hanbit|Rovi|1.6 T",0.07),("Dalmaji|Vala|1.6 D",0.06),("Sakura|Tano|2.5 Hybrid",0.05),("Kronberg|Rhena|2.0 D",0.04),("Carpatia|Brava|1.5 D",0.06),("Prairie|Mesa|2.0 D",0.04),("Lumen|Lorix|2.0 T",0.04),("Kaze|Hoshi|2.0",0.03),("Lyonel|Veluz|1.2 T",0.04)]},
Body{kind:"van",traffic:1.,class:Some(FourWheelClass::Van),paints:&["#e8e6e1","#bfc3c7","#8d9398","#2c2f33","#1d2a44","#7a1f1f","#b33a2c","#2f5140","#5b6d7c","#d9d2c0","#3f4a5a","#9a7b4f"],variants:&[]},
Body{kind:"taxi",traffic:1.,class:None,paints:&[],variants:&[]},
Body{kind:"pickup",traffic:0.5,class:None,paints:&[],variants:&[]},
Body{kind:"police",traffic:0.,class:None,paints:&[],variants:&[]},
Body{kind:"bike",traffic:1.6,class:None,paints:&[],variants:&[]},
Body{kind:"moto",traffic:1.2,class:None,paints:&[],variants:&[]},
Body{kind:"truck",traffic:0.,class:None,paints:&[],variants:&[]},
Body{kind:"artic",traffic:0.,class:None,paints:&[],variants:&[]},
Body{kind:"bus",traffic:0.,class:None,paints:&[],variants:&[]},
Body{kind:"minibus",traffic:0.,class:None,paints:&[],variants:&[]},
Body{kind:"fire",traffic:0.,class:None,paints:&[],variants:&[]},
Body{kind:"ambulance",traffic:0.,class:None,paints:&[],variants:&[]},
Body{kind:"garbage",traffic:0.,class:None,paints:&[],variants:&[]}
];
const COURIER_BOXES:&[&str]=&["#d70f64","#2fbf71","#0a9fdc"];
const WEEKDAY:[f64;24]=[0.04,0.02,0.02,0.01,0.02,0.03,0.21,0.41,0.6,0.63,0.64,0.65,0.65,0.65,0.73,0.88,1.,0.95,0.72,0.43,0.3,0.27,0.11,0.08];
const SATURDAY:[f64;24]=[0.06,0.04,0.03,0.02,0.02,0.02,0.12,0.17,0.21,0.28,0.36,0.42,0.43,0.44,0.47,0.48,0.5,0.51,0.49,0.4,0.33,0.29,0.13,0.1];
const SUNDAY:[f64;24]=[0.06,0.04,0.03,0.02,0.02,0.02,0.12,0.14,0.18,0.24,0.31,0.36,0.39,0.39,0.41,0.43,0.45,0.45,0.41,0.34,0.29,0.24,0.09,0.06];
