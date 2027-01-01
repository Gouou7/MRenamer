export const variableZh = {
  insertVariable: "插入变量",
  availableVariables: "可用变量",
  templateInputHelp: "可输入<Date>或<Modified:YYYYMMDD>等变量，或右键插入变量",
  variablesHelp: "适用于添加与补齐的内容及替换内容，支持变量与参数写法",
  variablesGuide: {
    syntaxLabel: "写法",
    syntax:
      "用于添加与替换内容，支持 <变量> 与 <变量:参数>，不区分大小写；字面量尖括号写为 << 和 >>",
    dateLabel: "日期",
    date: "支持 YYYY/YY/MM/M/DD/D/HH/H/mm/m/ss/s，按本地时区在预览时取值并沿用至执行",
    notesLabel: "处理",
    notes:
      "元数据非法字符自动替换为 _，兼容旧变量名；目录层数不足或信息缺失时标记错误",
  },
  variableExample: "示例 {{example}}",
  textCut: "剪切",
  textCopy: "复制",
  textPaste: "粘贴",
  textSelectAll: "全选",
  clipboardFailed: "无法访问剪贴板，输入内容已保留",
  clipboardChanged: "输入内容已更改，请重新执行剪贴板操作",
  templateAutocompleteLabel: "变量补全",
  templateNoMatches: "未找到匹配的变量",
  templateSamplePreview: "示例：{{name}}",
  dateFormatHelper: "日期格式",
  dateFormatPresets: "常用日期格式",
  searchVariablesPlaceholder: "搜索变量名称、代码或说明",
  allVariableCategories: "全部",
  insertVariableAction: "插入",
  openVariablesPanel: "浏览变量",
  variableCategories: {
    date: "日期与时间",
    name: "名称",
    parent: "上级目录",
    fileTime: "文件时间",
    media: "照片与视频",
    audio: "音频",
  },
  variableReasons: {
    parentMissing: "上级目录不存在",
    createdTimeUnavailable: "无法读取创建时间",
    modifiedTimeUnavailable: "无法读取修改时间",
    takenTimeUnavailable: "无法读取拍摄时间",
    mediaMetadataUnavailable: "无法读取媒体信息",
    audioTagUnavailable: "无法读取音频标签",
  },
  variables: {
    Date: { label: "当前日期", description: "当前日期，格式为年-月-日" },
    Time: { label: "当前时间", description: "当前时间，格式为时-分-秒" },
    DateTime: { label: "当前日期时间", description: "当前日期和时间，以_连接" },
    Year: { label: "当前年份", description: "当前年份，固定4位" },
    Month: { label: "当前月份", description: "当前月份，固定2位" },
    Day: { label: "当前日", description: "当前日，固定2位" },
    Now: {
      label: "自定义当前时间",
      description: "当前本地时间，可用参数自定义格式，例如 <Now:YYYYMMDD_HHmm>",
    },
    Name: { label: "原完整名称", description: "对象原名称，包含扩展名" },
    Stem: {
      label: "原主名称",
      description: "原名称去除最后一个扩展名；文件夹保留完整名称",
    },
    Ext: {
      label: "原扩展名",
      description: "原名称最后一个扩展名，不含点；无扩展名或为文件夹时为空",
    },
    CName: {
      label: "当前完整名称",
      description: "当前规则开始前的完整名称，包含前面规则的处理结果",
    },
    CStem: {
      label: "当前主名称",
      description: "当前规则开始前的名称去除最后一个扩展名；文件夹保留完整名称",
    },
    CExt: {
      label: "当前扩展名",
      description:
        "当前规则开始前的最后一个扩展名，不含点；无扩展名或为文件夹时为空",
    },
    Parent: {
      label: "上级目录名称",
      description: "对象原路径的上级目录名称，可指定层数，例如 <Parent:2>",
    },
    Created: {
      label: "创建时间",
      description:
        "文件或文件夹的创建时间，可自定义格式，如 <Created:YYYYMMDD>",
    },
    Modified: {
      label: "修改时间",
      description:
        "文件或文件夹的修改时间，可自定义格式，如 <Modified:YYYYMMDD>",
    },
    Taken: {
      label: "拍摄时间",
      description:
        "照片 EXIF 或视频容器的拍摄时间，可自定义格式，如 <Taken:YYYYMMDD>",
    },
    TakenOrModified: {
      label: "拍摄或修改时间",
      description:
        "优先使用拍摄时间，缺失时回退为修改时间并在预览提示，可自定义格式",
    },
    Camera: {
      label: "相机型号",
      description: "照片或视频的设备品牌与型号",
    },
    Width: {
      label: "像素宽度",
      description: "照片或视频的画面宽度（像素）",
    },
    Height: {
      label: "像素高度",
      description: "照片或视频的画面高度（像素）",
    },
    Duration: {
      label: "时长",
      description: "视频或音频时长，格式为 mm-ss 或 HH-mm-ss",
    },
    Title: {
      label: "曲目标题",
      description: "音频标签中的标题",
    },
    Artist: {
      label: "艺术家",
      description: "音频标签中的艺术家",
    },
    Album: {
      label: "专辑名称",
      description: "音频标签中的专辑名称",
    },
    AlbumArtist: {
      label: "专辑艺术家",
      description: "音频标签中的专辑艺术家",
    },
    Genre: {
      label: "流派",
      description: "音频标签中的流派",
    },
    Track: {
      label: "曲目编号",
      description: "音频曲目编号，可用参数指定补零位数，例如 <Track:2>",
    },
    Disc: {
      label: "碟号",
      description: "音频光盘编号，可用参数指定补零位数，例如 <Disc:2>",
    },
    ReleaseYear: {
      label: "发行年份",
      description: "音频标签中的发行年份",
    },
  },
};

export const variableEn = {
  insertVariable: "Insert variable",
  availableVariables: "Available variables",
  templateInputHelp:
    "Type variables such as <Date> or <Modified:YYYYMMDD>, or right-click to insert",
  variablesHelp:
    "Available in Add and pad and Replace fields with variable and parameter syntax",
  variablesGuide: {
    syntaxLabel: "Syntax",
    syntax:
      "Use in Add and Replace fields as <Var> or <Var:Param> (case-insensitive); write << and >> for literal brackets",
    dateLabel: "Dates",
    date: "Supports YYYY/YY/MM/M/DD/D/HH/H/mm/m/ss/s in local time, captured on preview and reused on rename",
    notesLabel: "Behavior",
    notes:
      "Invalid metadata characters become _, legacy names remain supported, and missing values mark an error",
  },
  variableExample: "Example {{example}}",
  textCut: "Cut",
  textCopy: "Copy",
  textPaste: "Paste",
  textSelectAll: "Select all",
  clipboardFailed: "Cannot access the clipboard Your input has been preserved",
  clipboardChanged: "Input changed Repeat the clipboard action",
  templateAutocompleteLabel: "Variable suggestions",
  templateNoMatches: "No matching variables",
  templateSamplePreview: "Sample: {{name}}",
  dateFormatHelper: "Date format",
  dateFormatPresets: "Common date formats",
  searchVariablesPlaceholder: "Search variable name, code, or description",
  allVariableCategories: "All",
  insertVariableAction: "Insert",
  openVariablesPanel: "Browse variables",
  variableCategories: {
    date: "Date and time",
    name: "Names",
    parent: "Parent folders",
    fileTime: "File times",
    media: "Photo and video",
    audio: "Audio",
  },
  variableReasons: {
    parentMissing: "Parent folder does not exist",
    createdTimeUnavailable: "Creation time is unavailable",
    modifiedTimeUnavailable: "Modification time is unavailable",
    takenTimeUnavailable: "Capture time is unavailable",
    mediaMetadataUnavailable: "Media metadata is unavailable",
    audioTagUnavailable: "Audio tags are unavailable",
  },
  variables: {
    Date: {
      label: "Current date",
      description: "Current date in YYYY-MM-DD format",
    },
    Time: {
      label: "Current time",
      description: "Current time in HH-mm-ss format",
    },
    DateTime: {
      label: "Current date and time",
      description: "Current date and time joined with _",
    },
    Year: {
      label: "Current year",
      description: "Current year with four digits",
    },
    Month: {
      label: "Current month",
      description: "Current month with two digits",
    },
    Day: {
      label: "Current day",
      description: "Current day of the month with two digits",
    },
    Now: {
      label: "Custom current time",
      description:
        "Current local time with custom format, such as <Now:YYYYMMDD_HHmm>",
    },
    Name: {
      label: "Original full name",
      description: "Original item name including its extension",
    },
    Stem: {
      label: "Original base name",
      description:
        "Original name without its last extension Folders use the full name",
    },
    Ext: {
      label: "Original extension",
      description:
        "Last original extension without the dot Empty for folders and names without an extension",
    },
    CName: {
      label: "Current full name",
      description:
        "Full name before the current rule, including changes from preceding rules",
    },
    CStem: {
      label: "Current base name",
      description:
        "Name before the current rule without its last extension Folders use the full name",
    },
    CExt: {
      label: "Current extension",
      description:
        "Last extension before the current rule, without the dot Empty for folders and names without an extension",
    },
    Parent: {
      label: "Parent folder name",
      description:
        "Parent folder name from the original path Pass a depth such as <Parent:2>",
    },
    Created: {
      label: "Creation time",
      description:
        "File or folder creation time with optional format such as <Created:YYYYMMDD>",
    },
    Modified: {
      label: "Modification time",
      description:
        "File or folder modification time with optional format such as <Modified:YYYYMMDD>",
    },
    Taken: {
      label: "Capture time",
      description:
        "Photo EXIF or video container capture time, e.g. <Taken:YYYYMMDD>",
    },
    TakenOrModified: {
      label: "Capture or modified time",
      description:
        "Uses capture time when available, falling back to modification time with a preview notice",
    },
    Camera: {
      label: "Camera model",
      description: "Device make and model from photo or video metadata",
    },
    Width: {
      label: "Width",
      description: "Photo or video width in pixels",
    },
    Height: {
      label: "Height",
      description: "Photo or video height in pixels",
    },
    Duration: {
      label: "Duration",
      description: "Video or audio duration formatted as mm-ss or HH-mm-ss",
    },
    Title: {
      label: "Title",
      description: "Track title from audio tags",
    },
    Artist: {
      label: "Artist",
      description: "Artist name from audio tags",
    },
    Album: {
      label: "Album",
      description: "Album name from audio tags",
    },
    AlbumArtist: {
      label: "Album artist",
      description: "Album artist from audio tags",
    },
    Genre: {
      label: "Genre",
      description: "Genre from audio tags",
    },
    Track: {
      label: "Track number",
      description:
        "Audio track number with optional zero-padding, e.g. <Track:2>",
    },
    Disc: {
      label: "Disc number",
      description:
        "Audio disc number with optional zero-padding, e.g. <Disc:2>",
    },
    ReleaseYear: {
      label: "Release year",
      description: "Release year from audio tags",
    },
  },
};
