const FLAGS = import.meta.glob<string>(
  "/node_modules/country-flag-icons/3x2/{GB,US,CA,AU,IE,ES,MX,FR,BE,CH,AT,DE,IT,PT,BR,RU,UA,BY,BG,RS,HR,BA,SI,SK,CZ,PL,HU,RO,MD,MK,AL,GR,TR,NL,SE,NO,DK,FI,IS,EE,LV,LT,GE,AM,AZ,KZ,UZ,MN,SA,EG,IL,IR,IQ,PK,IN,BD,LK,NP,MM,TH,VN,LA,KH,MY,ID,PH,JP,KR,CN,TW,HK,KE,ZA,ET}.svg",
  { eager: true, query: "?url", import: "default" },
);

/** the image of a country's flag, by its two letter code */
export function flagImage(country: string): string | undefined {
  return FLAGS[`/node_modules/country-flag-icons/3x2/${country}.svg`];
}
