export interface AddressField {
  label: string
  value: string
}

export interface AddressSection {
  title: string
  fields: AddressField[]
}

export interface AddressSample {
  id: string
  name: string
  region: string
  fields: AddressField[]
  sections: AddressSection[]
  formatted: string
}

interface CountrySpec {
  id: string
  name: string
  region: string
  build: () => { fields: AddressField[]; formatted: string }
}

function pick<T>(list: T[]): T {
  return list[Math.floor(Math.random() * list.length)]
}

function num(length: number) {
  return Array.from({ length }, () => Math.floor(Math.random() * 10)).join('')
}

function between(min: number, max: number) {
  return min + Math.floor(Math.random() * (max - min + 1))
}

const countries: CountrySpec[] = [
  {
    id: 'cn',
    name: '中国',
    region: '亚洲',
    build: () => {
      const province = pick(['浙江省', '江苏省', '广东省', '四川省', '湖北省', '山东省'])
      const city = pick(['杭州市', '南京市', '广州市', '成都市', '武汉市', '青岛市'])
      const district = pick(['西湖区', '玄武区', '天河区', '武侯区', '武昌区', '市南区'])
      const street = pick(['学院路', '中山路', '解放路', '人民路', '文三路', '建设路'])
      const no = between(1, 280)
      const postal = pick(['310000', '210000', '510000', '610000', '430000', '266000'])
      const line = `${province}${city}${district}${street}${no}号`
      return {
        fields: [
          { label: '省', value: province },
          { label: '城市', value: city },
          { label: '区县', value: district },
          { label: '街道', value: `${street}${no}号` },
          { label: '邮编', value: postal },
        ],
        formatted: `${line}\n${postal}`,
      }
    },
  },
  {
    id: 'jp',
    name: '日本',
    region: '亚洲',
    build: () => {
      const prefecture = pick(['北海道', '東京都', '大阪府', '京都府', '福岡県', '神奈川県'])
      const city = pick(['旭川市', '新宿区', '大阪市北区', '京都市左京区', '福岡市博多区', '横浜市中区'])
      const town = pick(['春草台', '西新宿', '梅田', '下鸭', '博多駅前', '山下町'])
      const block = `${between(1, 8)}-${between(1, 20)}-${between(1, 30)}`
      const postal = `${num(3)}-${num(4)}`
      return {
        fields: [
          { label: '都道府县', value: prefecture },
          { label: '市区町村', value: city },
          { label: '町名', value: town },
          { label: '番地', value: block },
          { label: '邮编', value: postal },
        ],
        formatted: `〒${postal}\n${prefecture}${city}${town}${block}`,
      }
    },
  },
  {
    id: 'kr',
    name: '韩国',
    region: '亚洲',
    build: () => {
      const city = pick(['서울특별시', '부산광역시', '인천광역시', '대구광역시'])
      const gu = pick(['강남구', '해운대구', '연수구', '중구'])
      const dong = pick(['역삼동', '우동', '송도동', '동성로'])
      const no = between(1, 120)
      const postal = num(5)
      return {
        fields: [
          { label: '市', value: city },
          { label: '区', value: gu },
          { label: '洞', value: dong },
          { label: '门牌', value: `${no}` },
          { label: '邮编', value: postal },
        ],
        formatted: `${postal}\n${city} ${gu} ${dong} ${no}`,
      }
    },
  },
  {
    id: 'tw',
    name: '中国台湾',
    region: '亚洲',
    build: () => {
      const city = pick(['台北市', '台中市', '高雄市', '台南市'])
      const district = pick(['大安区', '西屯区', '前金区', '中西区'])
      const road = pick(['忠孝东路', '台湾大道', '中正路', '民生路'])
      const section = between(1, 4)
      const no = between(1, 300)
      const postal = num(3)
      return {
        fields: [
          { label: '县市', value: city },
          { label: '区', value: district },
          { label: '路段', value: `${road}${section}段` },
          { label: '门牌', value: `${no}号` },
          { label: '邮编', value: postal },
        ],
        formatted: `${postal}\n${city}${district}${road}${section}段${no}号`,
      }
    },
  },
  {
    id: 'hk',
    name: '中国香港',
    region: '亚洲',
    build: () => {
      const region = pick(['香港岛', '九龙', '新界'])
      const district = pick(['中西区', '油尖旺', '沙田'])
      const street = pick(['皇后大道中', '弥敦道', '沙田正街'])
      const no = between(1, 180)
      const floor = between(1, 30)
      return {
        fields: [
          { label: '区域', value: region },
          { label: '地区', value: district },
          { label: '街道', value: `${street}${no}号` },
          { label: '楼层', value: `${floor}楼` },
        ],
        formatted: `${region}${district}${street}${no}号${floor}楼`,
      }
    },
  },
  {
    id: 'sg',
    name: '新加坡',
    region: '亚洲',
    build: () => {
      const street = pick(['Orchard Road', 'Serangoon Road', 'Clementi Avenue', 'Tampines Street'])
      const no = between(1, 400)
      const postal = num(6)
      return {
        fields: [
          { label: '街道', value: `${no} ${street}` },
          { label: '邮编', value: postal },
        ],
        formatted: `${no} ${street}\nSingapore ${postal}`,
      }
    },
  },
  {
    id: 'th',
    name: '泰国',
    region: '亚洲',
    build: () => {
      const road = pick(['Sukhumvit Road', 'Silom Road', 'Ratchadamri Road', 'Phahonyothin Road'])
      const district = pick(['Khlong Toei', 'Bang Rak', 'Pathum Wan', 'Chatuchak'])
      const province = pick(['Bangkok', 'Chiang Mai', 'Phuket'])
      const postal = num(5)
      const no = between(1, 200)
      return {
        fields: [
          { label: '门牌', value: `${no}` },
          { label: '路', value: road },
          { label: '区', value: district },
          { label: '府', value: province },
          { label: '邮编', value: postal },
        ],
        formatted: `${no} ${road}, ${district}\n${province} ${postal}`,
      }
    },
  },
  {
    id: 'vn',
    name: '越南',
    region: '亚洲',
    build: () => {
      const street = pick(['Nguyễn Huệ', 'Lê Lợi', 'Trần Hưng Đạo', 'Hai Bà Trưng'])
      const ward = pick(['Bến Nghé', 'Bến Thành', 'Hàng Bài'])
      const city = pick(['Thành phố Hồ Chí Minh', 'Hà Nội', 'Đà Nẵng'])
      const no = between(1, 180)
      return {
        fields: [
          { label: '门牌', value: `${no}` },
          { label: '街道', value: street },
          { label: '坊', value: ward },
          { label: '城市', value: city },
        ],
        formatted: `${no} ${street}, ${ward}\n${city}`,
      }
    },
  },
  {
    id: 'my',
    name: '马来西亚',
    region: '亚洲',
    build: () => {
      const street = pick(['Jalan Bukit Bintang', 'Jalan Ampang', 'Lorong Selamat', 'Jalan Penang'])
      const city = pick(['Kuala Lumpur', 'George Town', 'Johor Bahru'])
      const state = pick(['Wilayah Persekutuan', 'Pulau Pinang', 'Johor'])
      const postal = num(5)
      const no = between(1, 120)
      return {
        fields: [
          { label: '门牌', value: `${no}` },
          { label: '街道', value: street },
          { label: '城市', value: city },
          { label: '州', value: state },
          { label: '邮编', value: postal },
        ],
        formatted: `${no}, ${street}\n${postal} ${city}\n${state}`,
      }
    },
  },
  {
    id: 'id',
    name: '印度尼西亚',
    region: '亚洲',
    build: () => {
      const street = pick(['Jalan Sudirman', 'Jalan Thamrin', 'Jalan Malioboro', 'Jalan Asia Afrika'])
      const city = pick(['Jakarta Pusat', 'Yogyakarta', 'Bandung'])
      const province = pick(['DKI Jakarta', 'DI Yogyakarta', 'Jawa Barat'])
      const postal = num(5)
      const no = between(1, 90)
      return {
        fields: [
          { label: '街道', value: `${street} No. ${no}` },
          { label: '城市', value: city },
          { label: '省', value: province },
          { label: '邮编', value: postal },
        ],
        formatted: `${street} No. ${no}\n${city} ${postal}\n${province}`,
      }
    },
  },
  {
    id: 'ph',
    name: '菲律宾',
    region: '亚洲',
    build: () => {
      const street = pick(['Ayala Avenue', 'Rizal Street', 'Session Road', 'Colon Street'])
      const barangay = pick(['Bel-Air', 'Poblacion', 'Session', 'Santo Niño'])
      const city = pick(['Makati', 'Cebu City', 'Baguio', 'Davao City'])
      const postal = num(4)
      const no = between(1, 250)
      return {
        fields: [
          { label: '门牌', value: `${no}` },
          { label: '街道', value: street },
          { label: '村', value: barangay },
          { label: '城市', value: city },
          { label: '邮编', value: postal },
        ],
        formatted: `${no} ${street}, Barangay ${barangay}\n${city} ${postal}`,
      }
    },
  },
  {
    id: 'in',
    name: '印度',
    region: '亚洲',
    build: () => {
      const street = pick(['MG Road', 'Brigade Road', 'Park Street', 'Linking Road'])
      const area = pick(['Indiranagar', 'Bandra West', 'Connaught Place', 'T Nagar'])
      const city = pick(['Bengaluru', 'Mumbai', 'Kolkata', 'Chennai'])
      const state = pick(['Karnataka', 'Maharashtra', 'West Bengal', 'Tamil Nadu'])
      const pin = num(6)
      const no = between(1, 80)
      return {
        fields: [
          { label: '门牌', value: `${no}` },
          { label: '街道', value: street },
          { label: '地区', value: area },
          { label: '城市', value: city },
          { label: '邦', value: state },
          { label: 'PIN', value: pin },
        ],
        formatted: `${no}, ${street}\n${area}, ${city}\n${state} ${pin}`,
      }
    },
  },
  {
    id: 'us',
    name: '美国',
    region: '美洲',
    build: () => {
      const no = between(10, 9800)
      const street = pick(['Maple Street', 'Oak Avenue', 'Pine Road', 'Cedar Lane', 'Market Street'])
      const city = pick(['Austin', 'Seattle', 'Denver', 'Portland', 'Madison'])
      const state = pick(['TX', 'WA', 'CO', 'OR', 'WI'])
      const zip = num(5)
      return {
        fields: [
          { label: '门牌与街道', value: `${no} ${street}` },
          { label: '城市', value: city },
          { label: '州', value: state },
          { label: 'ZIP', value: zip },
        ],
        formatted: `${no} ${street}\n${city}, ${state} ${zip}`,
      }
    },
  },
  {
    id: 'ca',
    name: '加拿大',
    region: '美洲',
    build: () => {
      const no = between(10, 900)
      const street = pick(['King Street', 'Yonge Street', 'Robson Street', 'Rue Sainte-Catherine'])
      const city = pick(['Toronto', 'Vancouver', 'Montreal', 'Ottawa'])
      const province = pick(['ON', 'BC', 'QC', 'ON'])
      const postal = `${pick(['M', 'V', 'H', 'K'])}${between(1, 9)}${pick(['A', 'B', 'C'])} ${between(1, 9)}${pick(['X', 'Y', 'Z'])}${between(1, 9)}`
      return {
        fields: [
          { label: '门牌与街道', value: `${no} ${street}` },
          { label: '城市', value: city },
          { label: '省', value: province },
          { label: '邮编', value: postal },
        ],
        formatted: `${no} ${street}\n${city} ${province}  ${postal}`,
      }
    },
  },
  {
    id: 'mx',
    name: '墨西哥',
    region: '美洲',
    build: () => {
      const street = pick(['Avenida Reforma', 'Calle Madero', 'Avenida Insurgentes', 'Calle Juárez'])
      const colonia = pick(['Roma Norte', 'Centro', 'Condesa', 'Polanco'])
      const city = pick(['Ciudad de México', 'Guadalajara', 'Monterrey'])
      const state = pick(['CDMX', 'Jalisco', 'Nuevo León'])
      const cp = num(5)
      const no = between(1, 400)
      return {
        fields: [
          { label: '街道', value: `${street} ${no}` },
          { label: '社区', value: colonia },
          { label: '城市', value: city },
          { label: '州', value: state },
          { label: '邮编', value: cp },
        ],
        formatted: `${street} ${no}\nCol. ${colonia}\n${cp} ${city}, ${state}`,
      }
    },
  },
  {
    id: 'br',
    name: '巴西',
    region: '美洲',
    build: () => {
      const street = pick(['Avenida Paulista', 'Rua Augusta', 'Rua das Flores', 'Avenida Atlântica'])
      const bairro = pick(['Bela Vista', 'Consolação', 'Centro', 'Copacabana'])
      const city = pick(['São Paulo', 'Rio de Janeiro', 'Curitiba'])
      const state = pick(['SP', 'RJ', 'PR'])
      const cep = `${num(5)}-${num(3)}`
      const no = between(1, 2000)
      return {
        fields: [
          { label: '街道', value: `${street}, ${no}` },
          { label: '街区', value: bairro },
          { label: '城市', value: city },
          { label: '州', value: state },
          { label: 'CEP', value: cep },
        ],
        formatted: `${street}, ${no}\n${bairro}\n${cep} ${city} - ${state}`,
      }
    },
  },
  {
    id: 'gb',
    name: '英国',
    region: '欧洲',
    build: () => {
      const no = between(1, 120)
      const street = pick(['Baker Street', 'High Street', 'King Street', 'Church Road'])
      const city = pick(['London', 'Manchester', 'Edinburgh', 'Bristol'])
      const postcode = `${pick(['SW', 'M', 'EH', 'BS'])}${between(1, 9)} ${between(1, 9)}${pick(['AA', 'AB', 'BA'])}`
      return {
        fields: [
          { label: '门牌与街道', value: `${no} ${street}` },
          { label: '城市', value: city },
          { label: '邮编', value: postcode },
        ],
        formatted: `${no} ${street}\n${city}\n${postcode}`,
      }
    },
  },
  {
    id: 'de',
    name: '德国',
    region: '欧洲',
    build: () => {
      const street = pick(['Hauptstraße', 'Bahnhofstraße', 'Berliner Straße', 'Schlossallee'])
      const no = between(1, 90)
      const city = pick(['Berlin', 'München', 'Hamburg', 'Köln'])
      const plz = num(5)
      return {
        fields: [
          { label: '街道', value: `${street} ${no}` },
          { label: '邮编', value: plz },
          { label: '城市', value: city },
        ],
        formatted: `${street} ${no}\n${plz} ${city}`,
      }
    },
  },
  {
    id: 'fr',
    name: '法国',
    region: '欧洲',
    build: () => {
      const no = between(1, 80)
      const street = pick(['Rue de Rivoli', 'Avenue des Champs-Élysées', 'Rue Victor Hugo', 'Boulevard Saint-Germain'])
      const city = pick(['Paris', 'Lyon', 'Marseille', 'Toulouse'])
      const code = num(5)
      return {
        fields: [
          { label: '门牌与街道', value: `${no} ${street}` },
          { label: '邮编', value: code },
          { label: '城市', value: city },
        ],
        formatted: `${no} ${street}\n${code} ${city}`,
      }
    },
  },
  {
    id: 'it',
    name: '意大利',
    region: '欧洲',
    build: () => {
      const street = pick(['Via Roma', 'Via Garibaldi', 'Corso Vittorio Emanuele', 'Via Dante'])
      const no = between(1, 90)
      const city = pick(['Roma', 'Milano', 'Firenze', 'Napoli'])
      const province = pick(['RM', 'MI', 'FI', 'NA'])
      const cap = num(5)
      return {
        fields: [
          { label: '街道', value: `${street} ${no}` },
          { label: 'CAP', value: cap },
          { label: '城市', value: city },
          { label: '省', value: province },
        ],
        formatted: `${street} ${no}\n${cap} ${city} ${province}`,
      }
    },
  },
  {
    id: 'es',
    name: '西班牙',
    region: '欧洲',
    build: () => {
      const street = pick(['Calle Mayor', 'Gran Vía', 'Carrer de Balmes', 'Avenida de la Constitución'])
      const no = between(1, 80)
      const city = pick(['Madrid', 'Barcelona', 'Sevilla', 'Valencia'])
      const province = pick(['Madrid', 'Barcelona', 'Sevilla', 'Valencia'])
      const cp = num(5)
      return {
        fields: [
          { label: '街道', value: `${street} ${no}` },
          { label: '邮编', value: cp },
          { label: '城市', value: city },
          { label: '省', value: province },
        ],
        formatted: `${street} ${no}\n${cp} ${city}\n${province}`,
      }
    },
  },
  {
    id: 'nl',
    name: '荷兰',
    region: '欧洲',
    build: () => {
      const street = pick(['Damrak', 'Kalverstraat', 'Coolsingel', 'Oudegracht'])
      const no = between(1, 200)
      const city = pick(['Amsterdam', 'Rotterdam', 'Utrecht', 'Den Haag'])
      const postcode = `${num(4)} ${pick(['AB', 'CD', 'EF', 'GH'])}`
      return {
        fields: [
          { label: '街道', value: `${street} ${no}` },
          { label: '邮编', value: postcode },
          { label: '城市', value: city },
        ],
        formatted: `${street} ${no}\n${postcode} ${city}`,
      }
    },
  },
  {
    id: 'ru',
    name: '俄罗斯',
    region: '欧洲',
    build: () => {
      const street = pick(['ул. Тверская', 'Невский проспект', 'ул. Баумана', 'ул. Ленина'])
      const city = pick(['Москва', 'Санкт-Петербург', 'Казань', 'Новосибирск'])
      const no = between(1, 80)
      const index = num(6)
      return {
        fields: [
          { label: '街道', value: `${street}, д. ${no}` },
          { label: '城市', value: city },
          { label: '邮编', value: index },
        ],
        formatted: `${index}\n${city}\n${street}, д. ${no}`,
      }
    },
  },
  {
    id: 'au',
    name: '澳大利亚',
    region: '大洋洲',
    build: () => {
      const no = between(1, 200)
      const street = pick(['George Street', 'Collins Street', 'Queen Street', 'King William Street'])
      const suburb = pick(['Sydney', 'Melbourne', 'Brisbane', 'Adelaide'])
      const state = pick(['NSW', 'VIC', 'QLD', 'SA'])
      const postcode = num(4)
      return {
        fields: [
          { label: '门牌与街道', value: `${no} ${street}` },
          { label: '城区', value: suburb },
          { label: '州', value: state },
          { label: '邮编', value: postcode },
        ],
        formatted: `${no} ${street}\n${suburb} ${state} ${postcode}`,
      }
    },
  },
  {
    id: 'nz',
    name: '新西兰',
    region: '大洋洲',
    build: () => {
      const no = between(1, 180)
      const street = pick(['Queen Street', 'Lambton Quay', 'Colombo Street', 'Princes Street'])
      const suburb = pick(['Auckland CBD', 'Wellington Central', 'Christchurch Central', 'Dunedin Central'])
      const city = pick(['Auckland', 'Wellington', 'Christchurch', 'Dunedin'])
      const postcode = num(4)
      return {
        fields: [
          { label: '门牌与街道', value: `${no} ${street}` },
          { label: '城区', value: suburb },
          { label: '城市', value: city },
          { label: '邮编', value: postcode },
        ],
        formatted: `${no} ${street}\n${suburb}\n${city} ${postcode}`,
      }
    },
  },
]

export const addressApiPaths: Record<string, string> = {
  us: '/',
  jp: '/jp-address',
  cn: '/cn-address',
  kr: '/kr-address',
  tw: '/tw-address',
  hk: '/hk-address',
  sg: '/sg-address',
  th: '/th-address',
  vn: '/vn-address',
  my: '/my-address',
  ph: '/ph-address',
  ca: '/ca-address',
  gb: '/uk-address',
  de: '/de-address',
  fr: '/fr-address',
  it: '/it-address',
  es: '/es-address',
  nl: '/nl-address',
  ru: '/ru-address',
  au: '/au-address',
}

export const addressCountries = countries.map(({ id, name, region }) => ({ id, name, region }))

function filled(rows: Array<[string, string]>): AddressField[] {
  return rows.filter(([, value]) => value).map(([label, value]) => ({ label, value }))
}

export function addressFromRemote(id: string, raw: Record<string, unknown>): AddressSample {
  const country = addressCountries.find((item) => item.id === id) ?? addressCountries[0]
  const text = (key: string) => String(raw[key] ?? '').trim()
  const sections: AddressSection[] = [
    {
      title: '基本资料',
      fields: filled([
        ['全名', text('Full_Name')],
        ['中文名', text('Full_Name_Tran')],
        ['性别', text('Gender')],
        ['生日', text('Birthday')],
        ['Title', text('Title')],
        ['头发颜色', text('Hair_Color')],
      ]),
    },
    {
      title: '地址',
      fields: filled([
        ['街道', text('Address')],
        ['中文地址', text('Trans_Cn_Address')],
        ['英文地址', text('Trans_Address')],
        ['城市', text('City')],
        ['州', text('State')],
        ['州全称', text('State_Full')],
        ['邮编', text('Zip_Code')],
        ['电话号码', text('Telephone')],
        ['传真', text('Fax')],
        ['临时邮箱', text('Temporary_mail')],
      ]),
    },
    {
      title: '就业 & 信用卡',
      fields: filled([
        ['信用卡类型', text('Credit_Card_Type')],
        ['信用卡号', text('Credit_Card_Number')],
        ['CVV2', text('CVV2')],
        ['过期时间', text('Expires')],
        ['职业', text('Occupation')],
        ['公司名称', text('Company_Name')],
        ['公司规模', text('Company_Size')],
        ['就业状态', text('Employment_Status')],
        ['月薪', text('Monthly_Salary')],
        ['社会保障号', text('Social_Security_Number')],
      ]),
    },
    {
      title: '更多资料',
      fields: filled([
        ['用户名', text('Username')],
        ['密码', text('Password')],
        ['身高', text('Height')],
        ['体重', text('Weight')],
        ['血型', text('Blood_Type')],
        ['操作系统', text('System')],
        ['GUID', text('GUID')],
        ['浏览器 useragent', text('Browser_User_Agent')],
        ['教育背景', text('Educational_Background')],
        ['个人主页', text('Website')],
        ['安全问题', text('Security_Question')],
        ['问题答案', text('Security_Answer')],
      ]),
    },
  ].filter((section) => section.fields.length)
  const fields = sections.flatMap((section) => section.fields)
  const formatted = [text('Trans_Cn_Address'), text('Trans_Address'), text('Address')].find(Boolean) || text('Address')
  return {
    id: country.id,
    name: country.name,
    region: country.region,
    fields,
    sections,
    formatted,
  }
}

export function generateAddress(id: string): AddressSample {
  const country = countries.find((item) => item.id === id) ?? countries[0]
  const built = country.build()
  return {
    id: country.id,
    name: country.name,
    region: country.region,
    fields: built.fields,
    sections: [{ title: '地址', fields: built.fields }],
    formatted: built.formatted,
  }
}
