import { getSceneLayout, screenshotPath } from './showcase-scenes.mjs';

export const CAPTURE_TIME = '2026-10-15T09:42:00+08:00';
export const CAPTURE_TIMEZONE = 'Asia/Shanghai';

export function captureTimezone(language) {
  return language === 'fa' ? 'Asia/Tehran' : CAPTURE_TIMEZONE;
}

function emptyContactProfile() {
  return {
    firstName: '', lastName: '', gender: '', fatherName: '', nationalId: '', idNumber: '', idIssuePlace: '',
    companyType: '', registrationNumber: '', registrationDate: '', nationalEntityId: '', economicCode: '',
    taxNumber: '', ceoName: '', contactPersonId: '',
    mobiles: [], phones: [], faxes: [], extensions: [], emails: [], messengers: [], website: '',
    personnelCode: '', managerId: '', hireDate: '', building: '', floor: '', room: '', shift: '',
    contractor: { company: '', field: '', grade: '', contractNumber: '', contractStart: '', contractEnd: '', contractAmount: '', contactId: '', insurance: '', rating: '' },
    supplier: { category: '', brands: '', paymentTerms: '', settlementDays: '', iban: '', bank: '', minOrder: '', deliveryTime: '', deliveryZone: '' },
    addresses: [], anniversaryDate: '', lastContactAt: '', nextReminderAt: '', reminderFrequency: '', attachments: []
  };
}

export function createShowcaseFixture(sceneId, language) {
  screenshotPath(sceneId, language);
  const text = (zh, en, fa) => language === 'zh' ? zh : language === 'fa' ? (fa ?? en) : en;
  const stamp = '2026-10-12T00:00:00Z';
  const colors = ['#4FC9DA', '#E8C444', '#B8D935', '#4F55DA'];
  const categories = [text('项目', 'Project', 'پروژه'), text('学习', 'Learning', 'یادگیری'), text('生活', 'Life', 'زندگی')].map((name, position) => ({ id: `category-${position}`, name, color: colors[position], position, createdAt: stamp, updatedAt: stamp }));
  const eventTitles = text(
    ['十月目标梳理', '设计方向讨论', '阅读与摘录', '产品原型评审', '散步与放空', '项目进度同步', '学习小组讨论', '整理调研结论', '发布准备检查', '午间阅读', '每周项目回顾', '下一阶段规划', '知识分享', '月末复盘'],
    ['October goals', 'Design direction', 'Reading and notes', 'Prototype review', 'Walk and recharge', 'Project check-in', 'Study group', 'Research synthesis', 'Release checklist', 'Lunchtime reading', 'Weekly review', 'Next phase planning', 'Knowledge sharing', 'October reflection'],
    ['هدف‌های ماه', 'گفت‌وگو دربارهٔ جهت طراحی', 'خواندن و یادداشت‌برداری', 'بازبینی نمونهٔ اولیه', 'پیاده‌روی و تجدید انرژی', 'هم‌سنجی پروژه', 'جلسهٔ گروه مطالعه', 'جمع‌بندی پژوهش', 'بررسی فهرست انتشار', 'مطالعهٔ ناهار', 'بازبینی هفتگی', 'برنامه‌ریزی مرحلهٔ بعد', 'اشتراک دانش', 'مرور ماه']
  );
  const events = eventTitles.map((title, index) => {
    const day = [2, 5, 7, 9, 11, 13, 14, 15, 16, 18, 20, 22, 26, 29][index];
    const date = `2026-10-${String(day).padStart(2, '0')}`;
    const category = categories[index % categories.length];
    return { id: `event-${index}`, title, startAt: `${date}T02:00:00Z`, endAt: `${date}T03:00:00Z`, allDay: false, category: category.id, color: category.color, note: text('带上整理好的问题，讨论目标、进展与下一步行动。', 'Review prepared questions, agree on the goal and record the next concrete actions.', 'پرسش‌های آماده را مرور کنید، هدف را روشن کنید و قدم‌های بعدی را ثبت کنید.'), reminders: [], recurrence: null, occurrenceStartAt: null, startTz: null, endTz: null, rrule: null, seriesId: null, seriesStartAt: null, isOverridden: false, subscriptionId: null, createdAt: stamp, updatedAt: stamp };
  });
  const lanes = [text('待处理', 'To do', 'در انتظار'), text('进行中', 'In progress', 'در حال انجام'), text('待验收', 'In review', 'در بازبینی')].map((name, position) => ({ id: ['todo', 'doing', 'review'][position], name, color: colors[position], position, createdAt: stamp, updatedAt: stamp }));
  const tags = [text('设计', 'Design', 'طراحی'), text('研究', 'Research', 'پژوهش'), text('计划', 'Planning', 'برنامه‌ریزی')].map((name, index) => ({ id: `tag-${index}`, name, color: colors[index], archivedAt: null, createdAt: stamp, updatedAt: stamp }));
  const taskTitles = text(
    ['梳理发布清单', '准备评审材料', '确认本周里程碑', '整理阅读笔记', '完善产品原型', '撰写设计说明', '验证关键流程', '制定学习计划', '汇总讨论结论', '完成调研摘要', '归档项目资料', '整理灵感清单'],
    ['Outline release checklist', 'Prepare review materials', 'Confirm weekly milestones', 'Organize reading notes', 'Refine product prototype', 'Write design rationale', 'Verify key workflows', 'Plan learning sessions', 'Summarize decisions', 'Complete research digest', 'Archive project resources', 'Collect new ideas'],
    ['تدوین فهرست انتشار', 'آماده‌سازی مواد بازبینی', 'تأیید نقاط عطف هفته', 'مرتب‌سازی یادداشت‌های مطالعه', 'بهبود نمونهٔ اولیهٔ محصول', 'نوشتن توضیح طراحی', 'بررسی مسیرهای کلیدی', 'برنامه‌ریزی جلسات یادگیری', 'جمع‌بندی تصمیم‌ها', 'تکمیل خلاصهٔ پژوهش', 'بایگانی منابع پروژه', 'جمع‌آوری ایده‌های تازه']
  );
  const priorities = ['important_urgent', 'important_not_urgent', 'not_important_urgent', 'not_important_not_urgent'];
  const tasks = taskTitles.map((title, index) => ({ id: `task-${index}`, title, description: text('明确完成标准，记录关键结论，并安排下一步可执行的行动。', 'Define completion criteria, capture the key decisions and schedule a concrete next action.', 'معیار پایان کار را روشن کنید، تصمیم‌های کلیدی را ثبت کنید و یک اقدام مشخص برای قدم بعدی بگذارید.'), priority: priorities[index % 4], dueDate: `2026-10-${String(15 + index).padStart(2, '0')}`, completed: index >= 10, completedAt: index >= 10 ? stamp : null, laneId: lanes[Math.floor(index / 4)].id, boardPosition: index % 4, tagIds: [tags[index % 3].id], steps: [], createdAt: stamp, updatedAt: stamp }));
  const noteRows = text([
    ['本周的三件重要小事', '先完成项目评审，再整理阅读笔记，最后给周末留出空白。每天只选择一件最重要的事，做完后再处理零散任务。'],
    ['项目讨论记录', '目标：让第一次使用更清晰。\n结论：精简入口，保留明确反馈。\n下一步：验证原型并记录观察结果，整理成可供团队复用的检查清单。'],
    ['阅读摘录与思考', '阅读之后，用自己的话解释一个观点，再写下它与当前工作的联系。好的笔记应当帮助下一次行动，而不只是保存原文。'],
    ['学习计划', '周二练习基础概念，周四完成一个小练习，周末用完整案例复习。每次学习后记录一个问题，下次开始时先回答它。'],
    ['设计灵感', '把复杂信息分成清楚的小组，为重要内容保留留白。先检查文字是否准确，再考虑布局；每个操作都应当有明确的结果。'],
    ['周末留白清单', '去公园散步，做一顿简单的饭，读完书架上那一章。留出不被安排的时间，把注意力慢慢带回当下，感受日常生活里的细小变化。']
  ], [
    ['Three things for this week', 'Finish the project review, organize reading notes and leave room for the weekend. Choose one meaningful priority each morning before moving on to smaller tasks.'],
    ['Project discussion notes', 'Goal: make the first visit clearer.\nDecision: simplify entry points and keep feedback explicit.\nNext: validate the prototype and record observations.'],
    ['Reading and reflection', 'Explain one idea in your own words, then connect it to your current work. Useful notes should help you take the next action rather than simply store quotations.'],
    ['Learning plan', 'Practice core concepts on Tuesday, finish a small exercise on Thursday and revisit a complete example over the weekend. Write one question after each session.'],
    ['Design inspiration', 'Group related information and leave space around what matters. Check the wording before the layout. Every action should lead to a clear and understandable result.'],
    ['Room for the weekend', 'Walk through the park, cook something simple and finish the next chapter. Keep some time unscheduled and bring your attention back to the present.']
  ], [
    ['سه کار مهم این هفته', 'اول بازبینی پروژه را تمام کنید، بعد یادداشت‌های مطالعه را مرتب کنید و آخر هفته را خالی بگذارید. هر روز فقط یک کار مهم را انتخاب کنید و بعد سراغ کارهای پراکنده بروید.'],
    ['یادداشت گفت‌وگوی پروژه', 'هدف: اولین تجربهٔ استفاده روشن‌تر شود.\nتصمیم: ورودی‌ها ساده شوند و بازخورد صریح بماند.\nقدم بعدی: نمونهٔ اولیه را بررسی کنید و مشاهدات را ثبت کنید.'],
    ['نقل و اندیشهٔ خوانده‌ها', 'بعد از خواندن، یک ایده را با زبان خودتان توضیح دهید و آن را به کار فعلی‌تان وصل کنید. یادداشت خوب باید به اقدام بعدی کمک کند، نه اینکه فقط متن اصلی را نگه دارد.'],
    ['برنامهٔ یادگیری', 'سه‌شنبه مفاهیم پایه را تمرین کنید، پنجشنبه یک تمرین کوچک را تمام کنید و آخر هفته با یک مثال کامل مرور کنید. بعد از هر جلسه یک پرسش بنویسید.'],
    ['الهام طراحی', 'اطلاعات پیچیده را به گروه‌های روشن تقسیم کنید و برای محتوای مهم فضای خالی بگذارید. اول درستی متن را بررسی کنید، بعد چیدمان را؛ هر عمل باید نتیجهٔ روشنی داشته باشد.'],
    ['فهرست فراغت آخر هفته', 'در پارک قدم بزنید، یک غذای ساده بپزید و فصل بعدی کتاب را تمام کنید. زمانی را بدون برنامه بگذارید و توجه را آرام به لحظهٔ حال برگردانید.']
  ]);
  const notes = noteRows.map(([title, content], index) => ({ id: `note-${index}`, title, content, color: colors[index % 4], pinned: index < 2, styleVariant: index % 9, icon: ['smile', 'cool', 'spark', 'star', 'love', 'heart'][index], createdAt: stamp, updatedAt: stamp }));
  const stickerTexts = text(['专注当下', '先做重要的事', '让想法慢慢生长', '记录 · 思考 · 行动', '留一点时间给自己', '今天也有新的可能'], ['Be here, now', 'Start with what matters', 'Give ideas room to grow', 'Capture · Reflect · Act', 'Leave time for yourself', 'A fresh possibility today'], ['همین حالا، همین‌جا', 'از کار مهم شروع کن', 'به ایده‌ها فرصت رشد بده', 'ثبت · اندیشه · اقدام', 'کمی وقت برای خودت بگذار', 'امروز هم ممکن تازه‌ای هست']);
  const stickerBoard = { version: 1, revision: 0, objects: stickerTexts.map((value, index) => ({ id: `sticker-${index}`, kind: 'text', text: value, x: [70, 100, 80, 120, 80, 100][index], y: 40 + index * 88, width: 600, height: index === 0 ? 84 : 70, fontSize: index === 0 ? 54 : 30, color: ['#211F1C', '#30A6B6', '#716D66'][index % 3], bold: index < 2, italic: false, underline: false, align: 'center', rotation: 0, opacity: 100, locked: false })) };
  const positions = [
    { x: 70, y: 55, width: 430, height: 90, rotation: -6 },
    { x: 70, y: 180, width: 460, height: 70, rotation: 4 },
    { x: 160, y: 275, width: 550, height: 70, rotation: -4 },
    { x: 70, y: 365, width: 580, height: 70, rotation: 3 },
    { x: 90, y: 455, width: 600, height: 70, rotation: -3 },
    { x: 90, y: 525, width: 600, height: 60, rotation: 2 }
  ];
  stickerBoard.objects.forEach((object, index) => {
    Object.assign(object, positions[index]);
    if (index === 0) object.fontSize = language === 'fa' ? 40 : language === 'en' ? 44 : 54;
    if (index === 5) object.fontSize = 26;
    if (index === 1) object.text += ' ✨';
    if (index === 5) object.text += ' 😊';
  });
  stickerBoard.objects.unshift({ id: 'nowly-logo', kind: 'image', assetId: '00000000000000000000000000000001', style: 'original', x: 555, y: 45, width: 160, height: 160, rotation: 8, opacity: 100, locked: false });

  // --- Modules added after the original eight showcase scenes -----------------
  // The data is deliberately fictional: the README screenshots must never show
  // a real person, number or document.
  const contactProfile = (overrides = {}) => ({ ...emptyContactProfile(), ...overrides });
  const contact = (id, name, overrides = {}) => {
    const { profile, ...rest } = overrides;
    return {
      id, name, nickname: '', personality: 'individual', roles: [], isInternal: false, isFavorite: false,
      isActive: true, tags: [], photo: '', phone: '', extension: '', organization: '', jobTitle: '',
      companyName: '', email: '', address: '', birthday: '', categoryId: null, contractStatus: '', note: '',
      profile: contactProfile(profile), createdAt: stamp, updatedAt: stamp, ...rest
    };
  };
  const contactCategories = [
    { id: 'contact-cat-team', name: text('内部团队', 'Internal team', 'تیم داخلی'), color: '#4FC9DA', position: 0, createdAt: stamp, updatedAt: stamp },
    { id: 'contact-cat-customers', name: text('客户', 'Customers', 'مشتریان'), color: '#E8C444', position: 1, createdAt: stamp, updatedAt: stamp },
    { id: 'contact-cat-contractors', name: text('承包商', 'Contractors', 'پیمانکاران'), color: '#8B7BD8', position: 2, createdAt: stamp, updatedAt: stamp },
    { id: 'contact-cat-suppliers', name: text('供应商', 'Suppliers', 'تأمین‌کنندگان'), color: '#3FAE7A', position: 3, createdAt: stamp, updatedAt: stamp }
  ];
  const contacts = [
    contact('contact-1', text('萨拉·穆罕默迪', 'Sara Mohammadi', 'سارا محمدی'), {
      nickname: text('', '', 'سارا'), roles: ['colleague', 'manager'], isInternal: true, isFavorite: true,
      tags: [text('管理', 'Management', 'مدیریت')], phone: '۰۹۱۲۱۲۳۴۵۶۷', extension: '۱۰۲',
      organization: text('管理办公室', 'Management office', 'دفتر مدیریت'),
      jobTitle: text('项目经理', 'Project manager', 'مدیر پروژه'), email: 'sara.m@example.com',
      birthday: '1990-10-18', categoryId: 'contact-cat-team',
      note: text('负责季度规划与跨团队协调。', 'Owns quarterly planning and cross-team coordination.', 'مسئول برنامه‌ریزی فصلی و هماهنگی بین تیم‌ها.'),
      profile: { personnelCode: 'EMP-102', hireDate: '2019-04-01', building: 'ساختمان مرکزی', floor: '۲', room: '۲۰۴', lastContactAt: '2026-10-12' }
    }),
    contact('contact-2', text('阿米尔·雷扎伊', 'Amir Rezaei', 'امیر رضایی'), {
      roles: ['colleague'], isInternal: true, phone: '۰۹۱۲۲۲۲۳۳۴۴', extension: '۱۱۴',
      organization: text('技术部', 'Technical unit', 'واحد فنی'),
      jobTitle: text('网络工程师', 'Network engineer', 'کارشناس شبکه'), birthday: '1987-04-02',
      categoryId: 'contact-cat-team', profile: { personnelCode: 'EMP-114', building: 'ساختمان مرکزی', floor: '۱', room: '۱۱۰' }
    }),
    contact('contact-3', text('内加尔·卡里米', 'Negar Karimi', 'نگار کریمی'), {
      roles: ['colleague'], isInternal: true, phone: '۰۹۱۳۳۳۳۴۴۵۵', extension: '۱۲۱',
      organization: text('财务部', 'Finance unit', 'واحد مالی'),
      jobTitle: text('会计', 'Accountant', 'حسابدار'), categoryId: 'contact-cat-team',
      profile: { personnelCode: 'EMP-121', building: 'ساختمان مرکزی', floor: '۳', room: '۳۰۲' }
    }),
    contact('contact-4', text('阿夫塔布公司', 'Aftab Company', 'شرکت آفتاب'), {
      personality: 'legal', roles: ['customer'], companyName: text('阿夫塔布公司', 'Aftab Company', 'شرکت آفتاب'),
      organization: text('贸易', 'Trading', 'بازرگانی'), jobTitle: text('首席执行官', 'CEO', 'مدیرعامل'),
      phone: '۰۲۱۸۸۸۸۹۹۰۰', email: 'info@aftab.example', categoryId: 'contact-cat-customers',
      note: text('年度服务合同客户。', 'Annual service contract customer.', 'مشتری قرارداد سالانهٔ خدمات.')
    }),
    contact('contact-5', text('巴巴克·尼克普尔', 'Babak Nikpour', 'بابک نیک‌پور'), {
      roles: ['contractor', 'manager'], phone: '۰۹۱۲۵۵۵۶۶۷۷',
      organization: text('设施承包商', 'Facilities contractor', 'پیمانکار تأسیسات'),
      jobTitle: text('合同经理', 'Contract manager', 'مدیر پیمان'), categoryId: 'contact-cat-contractors',
      contractStatus: 'active',
      profile: { contractor: { company: 'نیک‌پور تأسیسات', field: 'تأسیسات مکانیکی', grade: '۳', contractNumber: 'CN-1405-018', contractStart: '2026-04-01', contractEnd: '2027-03-31', contractAmount: '۴۸۰۰۰۰۰۰۰', contactId: 'contact-1', insurance: 'دارد', rating: 'A' } }
    }),
    contact('contact-6', text('绿色商店', 'Green Store', 'فروشگاه سبز'), {
      personality: 'legal', roles: ['supplier'], companyName: text('绿色商店', 'Green Store', 'فروشگاه سبز'),
      phone: '۰۲۱۷۷۷۶۶۵۵۴', categoryId: 'contact-cat-suppliers', contractStatus: 'active',
      profile: { supplier: { category: 'لوازم اداری', brands: 'سبز، آفتاب', paymentTerms: '۳۰ روزه', settlementDays: '۳۰', iban: 'IR000000000000000000000000', bank: 'بانک نمونه', minOrder: '۵۰۰۰۰۰۰', deliveryTime: '۴۸ ساعت', deliveryZone: 'تهران' } }
    }),
    contact('contact-7', text('玛丽亚姆·谢里菲', 'Maryam Sharifi', 'مریم شریفی'), {
      roles: ['customer'], phone: '۰۹۱۲۹۹۸۸۷۷۶', birthday: '1985-10-05', categoryId: 'contact-cat-customers'
    }),
    contact('contact-8', text('阿里·卡泽米', 'Ali Kazemi', 'علی کاظمی'), {
      roles: ['colleague'], isInternal: true, phone: '۰۹۱۲۴۴۴۵۵۶۶', extension: '۱۳۰',
      organization: text('支持部', 'Support unit', 'واحد پشتیبانی'),
      jobTitle: text('支持专员', 'Support specialist', 'کارشناس پشتیبانی'), categoryId: 'contact-cat-team',
      profile: { personnelCode: 'EMP-130', building: 'ساختمان مرکزی', floor: '۱', room: '۱۲۵' }
    })
  ];

  const book = (id, title, author, overrides = {}) => ({
    id, title, author, translator: '', publisher: '', publishedYear: null, pages: null, isbn: '', category: '',
    tags: [], formats: ['physical'], status: 'unread', ownership: 'owned', location: '', loanDirection: null,
    loanPerson: '', loanDueDate: null, progressPages: 0, rating: null, isFavorite: false, recommender: '',
    notes: '', cover: '', purchaseDate: null, readingTarget: null, startedAt: null, finishedAt: null,
    createdAt: stamp, updatedAt: stamp, ...overrides
  });
  const books = [
    book('book-1', text('清晰之路', 'The Clear Path', 'راهِ روشن'), text('A. Rezaei', 'A. Rezaei', 'آ. رضایی'), {
      category: text('管理', 'Management', 'مدیریت'), formats: ['physical', 'ebook'], status: 'reading',
      pages: 320, progressPages: 148, rating: 4, isFavorite: true, location: text('书桌书架', 'Desk shelf', 'قفسهٔ اتاق کار'),
      purchaseDate: '2026-09-20', readingTarget: '2026-11-01', startedAt: '2026-09-22',
      notes: text('第 4 章关于复盘节奏。', 'Chapter 4 covers the review cadence.', 'فصل چهارم دربارهٔ ریتم بازبینی است.')
    }),
    book('book-2', text('无尽花园', 'Endless Garden', 'باغ بی‌انتها'), text('N. Karimi', 'N. Karimi', 'ن. کریمی'), {
      category: text('文学', 'Literature', 'ادبیات'), status: 'read', pages: 248, progressPages: 248,
      rating: 5, finishedAt: '2026-09-28', purchaseDate: '2026-08-01', isFavorite: true,
      recommender: text('萨拉', 'Sara', 'سارا')
    }),
    book('book-3', text('专注练习', 'The Focus Practice', 'تمرینِ تمرکز'), text('M. Sharifi', 'M. Sharifi', 'م. شریفی'), {
      category: text('自我提升', 'Self development', 'توسعهٔ فردی'), formats: ['ebook'], ownership: 'toBuy'
    }),
    book('book-4', text('小小灵感手册', 'Little Ideas Notebook', 'دفترِ کوچکِ ایده‌ها'), text('S. Mohammadi', 'S. Mohammadi', 'س. محمدی'), {
      category: text('创意', 'Creativity', 'خلاقیت'), formats: ['audio'], status: 'paused', pages: 180,
      progressPages: 60, ownership: 'owned', location: text('手机', 'Phone', 'گوشی')
    }),
    book('book-5', text('安静之城', 'The Quiet City', 'شهرِ آرام'), text('B. Nikpour', 'B. Nikpour', 'ب. نیک‌پور'), {
      category: text('小说', 'Fiction', 'داستان'), ownership: 'ordered', purchaseDate: '2026-10-05'
    }),
    book('book-6', text('工作的记忆', 'Memory at Work', 'حافظهٔ کار'), text('A. Kazemi', 'A. Kazemi', 'ع. کاظمی'), {
      category: text('专业', 'Professional', 'تخصصی'), formats: ['ebook', 'audio'], status: 'reading',
      pages: 410, progressPages: 90, loanDirection: 'borrowed', loanPerson: text('中央图书馆', 'Central library', 'کتابخانهٔ مرکزی'),
      loanDueDate: '2026-10-25', startedAt: '2026-10-02'
    })
  ];

  const plant = (id, name, species, wateringIntervalDays, lastWateredAt) => ({
    id, name, species, wateringIntervalDays, lastWateredAt, createdAt: stamp, updatedAt: stamp
  });
  const plants = [
    plant('plant-1', text('客厅龟背竹', 'Living-room monstera', 'مونسترای اتاق نشیمن'), 'monstera', 7, '2026-10-14T02:00:00Z'),
    plant('plant-2', text('窗边丝兰', 'Window yucca', 'یوکای کنار پنجره'), 'yucca', 10, '2026-10-07T02:00:00Z'),
    plant('plant-3', text('书房虎尾兰', 'Study snake plant', 'سانسوریای اتاق کار'), 'snakePlant', 14, '2026-10-01T02:00:00Z'),
    plant('plant-4', text('门厅变叶木', 'Hall croton', 'کرتونِ ورودی'), 'croton', 5, '2026-10-03T02:00:00Z'),
    plant('plant-5', text('走廊金钱树', 'Hall zz plant', 'زاموفیلیای راهرو'), 'zzPlant', 14, '2026-09-20T02:00:00Z')
  ];

  const lesson = (id, title, overrides = {}) => ({
    id, title, summary: '', body: '', category: 'project', sourceType: 'project', projectId: null,
    contactId: null, tags: [], severity: 'medium', visibility: 'private', status: 'open', author: '',
    occurredAt: null, reviewAt: null, sourceRef: '', isPinned: false, recurrenceCount: 0, lastOccurredAt: null,
    actions: [], createdAt: stamp, updatedAt: stamp, ...overrides
  });
  const lessons = [
    lesson('lesson-1', text('签字前重读合同', 'Re-read the contract before signing', 'بازبینی قرارداد پیش از امضا'), {
      summary: text('先核对付款与终止条款，再安排签署。', 'Check payment and termination clauses before scheduling the signature.', 'پیش از هماهنگی برای امضا، بندهای پرداخت و فسخ را دوباره بررسی کنید.'),
      body: text('上一次因为补充条款没有核对，交付时间被推迟了两周。', 'Last time an unchecked annex pushed delivery back by two weeks.', 'بار قبل، یک پیوست بررسی‌نشده تحویل را دو هفته عقب انداخت.'),
      category: 'mistake', sourceType: 'project', projectId: 'project-1', contactId: 'contact-1',
      tags: [text('合同', 'Contract', 'قرارداد')], severity: 'high', visibility: 'team', status: 'open',
      author: text('萨拉', 'Sara', 'سارا'), occurredAt: '2026-09-01', reviewAt: '2026-10-12', sourceRef: text('9 月 12 日会议', '12 September meeting', 'جلسهٔ ۱۲ شهریور'),
      isPinned: true, recurrenceCount: 2, lastOccurredAt: '2026-09-01',
      actions: [
        { id: 'lesson-action-1', text: text('法律检查清单', 'Legal checklist', 'چک‌لیست حقوقی'), done: true },
        { id: 'lesson-action-2', text: text('财务确认', 'Finance sign-off', 'تأیید مالی'), done: false }
      ],
      updatedAt: '2026-10-14T08:00:00Z'
    }),
    lesson('lesson-2', text('在会议中记录决定', 'Record decisions in the meeting', 'تصمیم‌ها را در همان جلسه ثبت کنید'), {
      summary: text('会议结束前把决定和负责人写进记录。', 'Write decisions and owners into the minutes before the meeting ends.', 'پیش از پایان جلسه، تصمیم‌ها و مسئول هرکدام را در صورت‌جلسه بنویسید.'),
      category: 'process', sourceType: 'meeting', contactId: 'contact-2', tags: [text('会议', 'Meetings', 'جلسات')],
      severity: 'medium', status: 'open', author: text('阿米尔', 'Amir', 'امیر'), occurredAt: '2026-09-18',
      reviewAt: '2026-10-20', recurrenceCount: 1, lastOccurredAt: '2026-09-18',
      actions: [{ id: 'lesson-action-3', text: text('会前准备模板', 'Prepare a template', 'آماده‌سازی قالب'), done: false }],
      updatedAt: '2026-10-13T09:00:00Z'
    }),
    lesson('lesson-3', text('明确估算评审时间', 'Estimate review time explicitly', 'زمان بازبینی را صریح تخمین بزنید'), {
      summary: text('把评审时间写进计划，而不是默认“有空再做”。', 'Put review time on the plan instead of assuming there will be room.', 'زمان بازبینی را در برنامه بنویسید، نه اینکه فرض کنید جایی برایش باز می‌شود.'),
      category: 'project', sourceType: 'project', projectId: 'project-1', severity: 'medium', status: 'applied',
      author: text('萨拉', 'Sara', 'سارا'), occurredAt: '2026-08-20', reviewAt: '2026-09-25', isPinned: true,
      actions: [{ id: 'lesson-action-4', text: text('计划中预留半天', 'Reserve half a day', 'نیم‌روز در برنامه رزرو شد'), done: true }],
      updatedAt: '2026-10-12T10:00:00Z'
    }),
    lesson('lesson-4', text('升级前先备份', 'Back up before upgrading', 'پیش از به‌روزرسانی پشتیبان بگیرید'), {
      summary: text('升级前导出备份，升级后立刻验证恢复。', 'Export a backup before an upgrade and verify a restore right after.', 'قبل از به‌روزرسانی خروجی پشتیبان بگیرید و بعد از آن بازیابی را بررسی کنید.'),
      category: 'technical', sourceType: 'mistake', severity: 'high', status: 'open', author: text('阿里', 'Ali', 'علی'),
      occurredAt: '2026-07-11', reviewAt: '2026-10-10', recurrenceCount: 3, lastOccurredAt: '2026-09-30',
      tags: [text('备份', 'Backup', 'پشتیبان')],
      actions: [
        { id: 'lesson-action-5', text: text('自动备份已开启', 'Automatic backup is on', 'پشتیبان خودکار فعال شد'), done: true },
        { id: 'lesson-action-6', text: text('恢复演练', 'Restore drill', 'تمرین بازیابی'), done: false }
      ],
      updatedAt: '2026-10-11T07:00:00Z'
    }),
    lesson('lesson-5', text('尽早谈预算', 'Talk about budget early', 'دربارهٔ بودجه زودتر صحبت کنید'), {
      summary: text('范围讨论一开始就把预算边界说清楚。', 'Set the budget boundary at the start of the scope conversation.', 'مرز بودجه را از همان ابتدای گفت‌وگو دربارهٔ دامنه روشن کنید.'),
      category: 'advice', sourceType: 'advice', severity: 'low', status: 'applied', author: text('内加尔', 'Negar', 'نگار'),
      occurredAt: '2026-06-15', actions: [], updatedAt: '2026-10-09T11:00:00Z'
    }),
    lesson('lesson-6', text('每月复查成本', 'Review monthly costs', 'هزینه‌های ماهانه را مرور کنید'), {
      summary: text('每月固定一天检查订阅和分期。', 'Check subscriptions and instalments on a fixed day each month.', 'یک روز ثابت در ماه، اشتراک‌ها و اقساط را بررسی کنید.'),
      category: 'financial', sourceType: 'process', severity: 'medium', status: 'open', author: text('内加尔', 'Negar', 'نگار'),
      reviewAt: '2026-11-01', recurrenceCount: 4, lastOccurredAt: '2026-10-01',
      actions: [{ id: 'lesson-action-7', text: text('列出固定订阅', 'List fixed subscriptions', 'فهرست اشتراک‌های ثابت'), done: false }],
      updatedAt: '2026-10-08T12:00:00Z'
    })
  ];
  const lessonTaxonomy = [
    { id: 'lesson-tax-1', kind: 'category', name: text('客户沟通', 'Customer care', 'ارتباط با مشتری'), color: '#E7A3B8', position: 0, createdAt: stamp, updatedAt: stamp },
    { id: 'lesson-tax-2', kind: 'source', name: text('工作坊', 'Workshop', 'کارگاه'), color: '#8B7BD8', position: 0, createdAt: stamp, updatedAt: stamp }
  ];

  const payment = (id, entryId, amount, paidAt, method, note) => ({
    id, entryId, amount, paidAt, method, note, createdAt: stamp, updatedAt: stamp
  });
  const financeEntry = (id, overrides = {}) => ({
    id, direction: 'receivable', entryType: 'simple', partyName: '', contactId: null, title: '', amount: 0,
    currency: 'IRT', issueDate: null, dueDate: null, installmentCount: null, installmentAmount: null, notes: '',
    tags: [], paidTotal: 0, paymentCount: 0, status: 'open', createdAt: stamp, updatedAt: stamp, payments: [],
    ...overrides
  });
  const financeEntries = [
    financeEntry('finance-1', {
      direction: 'payable', entryType: 'loan', partyName: text('示例银行', 'Sample Bank', 'بانک نمونه'), contactId: null,
      title: text('设备贷款', 'Equipment loan', 'وام تجهیزات'), amount: 120000000, paidTotal: 40000000,
      issueDate: '2026-06-01', dueDate: '2026-10-18', installmentCount: 12, installmentAmount: 10000000,
      status: 'partial', paymentCount: 4,
      notes: text('每月 18 日自动扣款。', 'Automatically deducted on the 18th of each month.', 'هر ماه در ۱۸ام به‌صورت خودکار کسر می‌شود.'),
      payments: [
        payment('finance-pay-1', 'finance-1', 10000000, '2026-07-18', 'transfer', text('第 1 期', 'Instalment 1', 'قسط ۱')),
        payment('finance-pay-2', 'finance-1', 10000000, '2026-08-18', 'transfer', text('第 2 期', 'Instalment 2', 'قسط ۲')),
        payment('finance-pay-3', 'finance-1', 10000000, '2026-09-18', 'transfer', text('第 3 期', 'Instalment 3', 'قسط ۳')),
        payment('finance-pay-4', 'finance-1', 10000000, '2026-10-18', 'transfer', text('第 4 期', 'Instalment 4', 'قسط ۴'))
      ]
    }),
    financeEntry('finance-2', {
      direction: 'receivable', partyName: text('阿夫塔布公司', 'Aftab Company', 'شرکت آفتاب'), contactId: 'contact-4',
      title: text('年度服务', 'Annual service', 'خدمات سالانه'), amount: 85000000, issueDate: '2026-09-25',
      dueDate: '2026-10-25', status: 'open',
      notes: text('发票已发送，等待财务确认。', 'Invoice sent, waiting for finance confirmation.', 'صورتحساب ارسال شده و منتظر تأیید مالی است.')
    }),
    financeEntry('finance-3', {
      direction: 'payable', partyName: text('绿色商店', 'Green Store', 'فروشگاه سبز'), contactId: 'contact-6',
      title: text('办公用品', 'Office supplies', 'لوازم اداری'), amount: 12500000, paidTotal: 12500000,
      issueDate: '2026-09-01', dueDate: '2026-09-20', status: 'settled', paymentCount: 1,
      payments: [payment('finance-pay-5', 'finance-3', 12500000, '2026-09-18', 'card', text('已结清', 'Settled', 'تسویه شد'))]
    }),
    financeEntry('finance-4', {
      direction: 'receivable', partyName: text('玛丽亚姆·谢里菲', 'Maryam Sharifi', 'مریم شریفی'), contactId: 'contact-7',
      title: text('咨询费', 'Consulting fee', 'حق‌الزحمهٔ مشاوره'), amount: 30000000, paidTotal: 10000000,
      issueDate: '2026-08-10', dueDate: '2026-10-10', status: 'overdue', paymentCount: 1,
      notes: text('剩余款项已逾期，需要跟进。', 'The remaining balance is overdue and needs follow-up.', 'ماندهٔ پرداخت از موعد گذشته و نیاز به پیگیری دارد.'),
      payments: [payment('finance-pay-6', 'finance-4', 10000000, '2026-08-25', 'transfer', text('首付款', 'Deposit', 'پیش‌پرداخت'))]
    }),
    financeEntry('finance-5', {
      direction: 'payable', entryType: 'loan', partyName: text('巴巴克·尼克普尔', 'Babak Nikpour', 'بابک نیک‌پور'), contactId: 'contact-5',
      title: text('设施工程分期', 'Facilities work', 'تأسیسات'), amount: 48000000, paidTotal: 16000000,
      issueDate: '2026-08-01', dueDate: '2026-11-02', installmentCount: 6, installmentAmount: 8000000,
      status: 'partial', paymentCount: 2,
      payments: [
        payment('finance-pay-7', 'finance-5', 8000000, '2026-09-02', 'cheque', text('第 1 期', 'Instalment 1', 'قسط ۱')),
        payment('finance-pay-8', 'finance-5', 8000000, '2026-10-02', 'cheque', text('第 2 期', 'Instalment 2', 'قسط ۲'))
      ]
    }),
    financeEntry('finance-6', {
      direction: 'receivable', partyName: text('阿里·卡泽米', 'Ali Kazemi', 'علی کاظمی'), contactId: 'contact-8',
      title: text('差旅报销', 'Travel reimbursement', 'هزینهٔ سفر'), amount: 9800000, issueDate: '2026-10-01',
      dueDate: '2026-10-14', status: 'open'
    })
  ];

  const meeting = (id, title, overrides = {}) => ({
    id, title, agenda: '', minutes: '', location: '', startsAt: '2026-10-15T10:00', endsAt: '2026-10-15T11:00',
    status: 'planned', projectId: null, attendees: [], items: [], createdAt: stamp, updatedAt: stamp, ...overrides
  });
  const meetings = [
    meeting('meeting-1', text('项目周会', 'Weekly project sync', 'هم‌سنجی هفتگی پروژه'), {
      agenda: text('回顾进展、确定下一版范围、分配行动项。', 'Review progress, agree the next scope and assign actions.', 'مرور پیشرفت، تعیین دامنهٔ نسخهٔ بعد و تقسیم اقدام‌ها.'),
      location: text('二楼会议室', 'Meeting room, 2nd floor', 'اتاق جلسات — طبقهٔ دوم'), projectId: 'project-1',
      attendees: [
        { contactId: 'contact-1', required: true, attendance: 'unknown', lateMinutes: 0 },
        { contactId: 'contact-2', required: true, attendance: 'unknown', lateMinutes: 0 },
        { contactId: 'contact-3', required: false, attendance: 'unknown', lateMinutes: 0 }
      ],
      items: [
        { id: 'meeting-item-1', kind: 'agenda', title: text('确认发布清单', 'Confirm the release checklist', 'تأیید فهرست انتشار'), ownerContactId: 'contact-1', dueDate: '2026-10-18', taskId: null, position: 0 },
        { id: 'meeting-item-2', kind: 'agenda', title: text('检查合同附件', 'Review the contract annex', 'بررسی پیوست قرارداد'), ownerContactId: 'contact-3', dueDate: '2026-10-20', taskId: null, position: 1 },
        { id: 'meeting-item-3', kind: 'followup', title: text('发送会议纪要', 'Send the minutes', 'ارسال صورت‌جلسه'), ownerContactId: 'contact-1', dueDate: '2026-10-16', taskId: null, position: 0 }
      ]
    }),
    meeting('meeting-2', text('承包商合同评审', 'Contractor contract review', 'بازبینی قرارداد پیمانکار'), {
      startsAt: '2026-10-16T09:30', endsAt: '2026-10-16T10:30',
      agenda: text('核对范围、付款计划和保险文件。', 'Check scope, payment plan and insurance documents.', 'بررسی دامنه، برنامهٔ پرداخت و مدارک بیمه.'),
      location: text('财务办公室', 'Finance office', 'دفتر مالی'), projectId: 'project-2',
      attendees: [
        { contactId: 'contact-3', required: true, attendance: 'unknown', lateMinutes: 0 },
        { contactId: 'contact-5', required: true, attendance: 'unknown', lateMinutes: 0 }
      ],
      items: [
        { id: 'meeting-item-4', kind: 'agenda', title: text('保险有效期', 'Insurance validity', 'اعتبار بیمه'), ownerContactId: 'contact-5', dueDate: '2026-10-16', taskId: null, position: 0 }
      ]
    }),
    meeting('meeting-3', text('技术团队会议', 'Technical team meeting', 'جلسهٔ تیم فنی'), {
      startsAt: '2026-10-10T11:00', endsAt: '2026-10-10T12:00', status: 'held',
      agenda: text('网络升级和备份演练。', 'Network upgrade and backup drill.', 'به‌روزرسانی شبکه و تمرین پشتیبان‌گیری.'),
      minutes: text('升级窗口定在周六，备份演练下周三。', 'Upgrade window set for Saturday; backup drill next Wednesday.', 'پنجرهٔ به‌روزرسانی برای شنبه و تمرین پشتیبان برای چهارشنبهٔ بعد تعیین شد.'),
      location: text('技术部', 'Technical unit', 'واحد فنی'), projectId: 'project-2',
      attendees: [
        { contactId: 'contact-2', required: true, attendance: 'present', lateMinutes: 0 },
        { contactId: 'contact-8', required: true, attendance: 'late', lateMinutes: 12 },
        { contactId: 'contact-3', required: false, attendance: 'excused', lateMinutes: 0 }
      ],
      items: [
        { id: 'meeting-item-5', kind: 'followup', title: text('安排备份演练', 'Schedule the backup drill', 'زمان‌بندی تمرین پشتیبان'), ownerContactId: 'contact-2', dueDate: '2026-10-21', taskId: null, position: 0 }
      ]
    })
  ];

  const project = (id, name, overrides = {}) => ({
    id, name, description: '', color: '#4FC9DA', status: 'active', ownerContactId: null, startDate: null,
    dueDate: null, tags: [], createdAt: stamp, updatedAt: stamp, archivedAt: null, taskCount: 0, openCount: 0,
    inProgressCount: 0, doneCount: 0, overdueCount: 0, meetingCount: 0, lastActivityAt: null, ...overrides
  });
  const projects = [
    project('project-1', text('网站改版', 'Website redesign', 'بازطراحی وب‌سایت'), {
      description: text('让首次访问更清晰，并统一内容结构。', 'Make the first visit clearer and unify the content structure.', 'اولین بازدید را روشن‌تر کنیم و ساختار محتوا را یکدست کنیم.'),
      color: '#4FC9DA', ownerContactId: 'contact-1', startDate: '2026-09-01', dueDate: '2026-11-15',
      tags: [text('设计', 'Design', 'طراحی')], taskCount: 18, openCount: 5, inProgressCount: 3, doneCount: 10,
      overdueCount: 1, meetingCount: 3, lastActivityAt: '2026-10-14T09:00:00Z'
    }),
    project('project-2', text('内部服务器部署', 'Internal server rollout', 'استقرار سرور داخلی'), {
      description: text('在局域网内提供稳定访问与备份。', 'Provide stable access and backups inside the local network.', 'دسترسی پایدار و پشتیبان‌گیری در شبکهٔ داخلی.'),
      color: '#8B7BD8', ownerContactId: 'contact-2', startDate: '2026-08-15', dueDate: '2026-10-30',
      tags: [text('基础设施', 'Infrastructure', 'زیرساخت')], taskCount: 12, openCount: 4, inProgressCount: 2, doneCount: 6,
      overdueCount: 0, meetingCount: 2, lastActivityAt: '2026-10-13T15:00:00Z'
    }),
    project('project-3', text('年度报告', 'Annual report', 'گزارش سالانه'), {
      description: text('整理全年工作与财务摘要。', 'Collect the year’s work and financial summary.', 'جمع‌بندی کارها و خلاصهٔ مالی سال.'),
      color: '#E8C444', status: 'paused', ownerContactId: 'contact-3', startDate: '2026-07-01', dueDate: '2026-12-20',
      tags: [text('报告', 'Reporting', 'گزارش')], taskCount: 9, openCount: 6, inProgressCount: 1, doneCount: 2,
      overdueCount: 0, meetingCount: 1, lastActivityAt: '2026-10-01T10:00:00Z'
    })
  ];

  const active = sceneId === 'focus';
  return {
    language, sceneId, layout: getSceneLayout(sceneId), events, categories, notes, stickerBoard,
    contacts, contactCategories, books, plants, lessons, lessonTaxonomy, financeEntries, meetings, projects,
    taskWorkspace: { tasks, lanes, tags, defaultLaneId: 'todo', viewPreferences: {} },
    settings: { wallpaperEnabled: false, launchAtLogin: false, targetMonitorId: null, density: 'balanced', weekStart: language === 'fa' ? 'saturday' : 'monday', dateFormat: 'localized', showWeekends: true, iconStyle: 'duotone', hideTopbarInWallpaper: true, quickPanelEnabled: false, quickPanelShortcut: 'Ctrl+Space', screenshotShortcut: 'Ctrl+Alt+A', screenshotHistoryShortcut: 'Ctrl+Alt+H', recentColors: [] },
    timeSettings: { displayContent: active ? 'focus' : 'clocks', focusPreferences: { defaultMinutes: 25 }, appearance: { mode: 'digital', layout: 'stacked', hourCycle: 'h23', showSeconds: false, showLabel: true, showDate: language !== 'en', showDifference: language !== 'en', fontMode: 'auto', fontSize: 96 }, clocks: [
      { id: 'shanghai', label: text('上海', 'Shanghai', 'تهران'), timeZone: language === 'fa' ? 'Asia/Tehran' : 'Asia/Shanghai' },
      { id: 'london', label: text('伦敦', 'London', 'لندن'), timeZone: 'Europe/London' },
      { id: 'new-york', label: text('纽约', 'New York', 'نیویورک'), timeZone: 'America/New_York' }
    ] },
    focusSnapshot: { status: active ? 'running' : 'idle', sessionId: active ? 'showcase-focus' : null, plannedSeconds: 1500, remainingSeconds: active ? 1122 : 1500, focusedSeconds: active ? 378 : 0, startedAt: active ? '2026-10-15T01:35:42Z' : null, stageSequence: active ? 1 : 0, stageChangedAt: active ? '2026-10-15T01:35:42Z' : null }
  };
}

// This function is serialized into the browser; keep it free of module dependencies.
export function createFixtureBackend(fixture) {
  let listenerId = 0;
  let stickerBoard = structuredClone(fixture.stickerBoard);
  return async (command, args = {}) => {
    if (command === 'read_sticker_image') {
      if (args.id !== '00000000000000000000000000000001' || !fixture.logoBytes?.length) throw new Error('Missing showcase Nowly logo image');
      return [...fixture.logoBytes];
    }
    if (command === 'save_sticker_board') {
      stickerBoard = structuredClone({ ...args.board, revision: stickerBoard.revision + 1 });
      return structuredClone(stickerBoard);
    }
    const values = {
      get_time_settings: fixture.timeSettings, get_sticker_board: stickerBoard,
      get_app_settings: fixture.settings, get_task_workspace_snapshot: fixture.taskWorkspace,
      list_notes: fixture.notes, list_module_layout: fixture.layout, list_categories: fixture.categories,
      list_tasks: fixture.taskWorkspace.tasks, get_focus_timer_snapshot: fixture.focusSnapshot,
      get_pending_focus_completion: null, check_for_update: null, list_alarms: [], list_calendar_subscriptions: [],
      list_oauth_accounts: [], list_external_events_in_range: [], list_focus_sessions: [], list_attachments: [],
      list_custom_modules: [], list_monitors: [],
      list_projects: fixture.projects, list_contacts: fixture.contacts,
      list_contact_categories: fixture.contactCategories, list_books: fixture.books,
      list_meetings: fixture.meetings, list_lessons: fixture.lessons,
      list_lesson_taxonomy: fixture.lessonTaxonomy, list_finance_entries: fixture.financeEntries,
      list_plants: fixture.plants, get_window_mode: 'foreground', list_monitor_wallpaper_areas: []
    };
    if (Object.hasOwn(values, command)) return structuredClone(values[command]);
    if (command === 'list_events_in_range') return structuredClone(fixture.events.filter(event => event.startAt >= args.range.startAt && event.startAt < args.range.endAtExclusive));
    if (command === 'get_focus_statistics') return { totalFocusedSeconds: 3000, completedCount: 2, interruptedCount: 0, completionRate: 1, points: (args.boundaries ?? []).map(boundary => ({ period: boundary.period, focusedSeconds: 0, completedCount: 0, interruptedCount: 0 })) };
    if (command === 'plugin:event|listen') return ++listenerId;
    if (['plugin:event|unlisten', 'plugin:event|emit', 'plugin:event|emit_to'].includes(command)) return null;
    throw new Error(`Unsupported showcase IPC command: ${command}`);
  };
}
