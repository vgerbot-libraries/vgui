export type ComponentLocale = 'en' | 'zh-cn';

export interface ComponentDocEntry {
  slug: string;
  title: Record<ComponentLocale, string>;
  example: string;
  sourceFunction?: string;
  interactive: boolean;
}

export interface ComponentCategory {
  slug: 'actions-and-form-controls' | 'data-display' | 'navigation-and-layout' | 'overlays-and-feedback';
  title: Record<ComponentLocale, string>;
  description: Record<ComponentLocale, string>;
  components: ComponentDocEntry[];
}

const entry = (
  slug: string,
  zhTitle: string,
  interactive: boolean,
  example = slug,
  sourceFunction?: string,
): ComponentDocEntry => {
  const en =
    slug === 'otp_input'
      ? 'OTP Input'
      : slug
          .split('_')
          .map((word) => word[0].toUpperCase() + word.slice(1))
          .join(' ');
  return {
    slug,
    title: { en, 'zh-cn': `${en} · ${zhTitle}` },
    example,
    sourceFunction,
    interactive,
  };
};

export const componentCategories: ComponentCategory[] = [
  {
    slug: 'actions-and-form-controls',
    title: { en: 'Actions & Form Controls', 'zh-cn': '操作与表单控件' },
    description: {
      en: 'Buttons, inputs, selection controls, forms, and other action-oriented components.',
      'zh-cn': '按钮、输入框、选择控件、表单及其他操作类组件。',
    },
    components: [
      entry('attachment', '附件', true),
      entry('button', '按钮', true, 'click_button', 'fn click_button()'),
      entry('button_group', '按钮组', true),
      entry('calendar', '日历', true),
      entry('checkbox', '复选框', true),
      entry('clipboard', '复制到剪贴板', true),
      entry('code_editor', '代码编辑器', true),
      entry('combobox', '组合框', true),
      entry('command_palette', '命令面板', true),
      entry('date_picker', '日期选择器', true),
      entry('dropdown_button', '下拉按钮', true),
      entry('form_field', '表单字段', true),
      entry('input', '文本输入框', true, 'text_field'),
      entry('number_input', '数字输入框', true),
      entry('otp_input', '验证码输入框', true),
      entry('questionnaire', '问卷', true),
      entry('radio', '单选框', true),
      entry('rating', '评分', true),
      entry('multi_select', '多选器', true, 'multi_select', 'fn multi_select()'),
      entry('select', '选择器', true, 'language_select', 'fn language_select()'),
      entry('setting', '设置项', true),
      entry('slider', '滑块', true),
      entry('switch', '开关', true),
      entry('time_field', '时间输入框', true),
      entry('toggle', '切换按钮', true),
      entry('toggle_group', '切换按钮组', true),
      entry('touch_selection', '文本选择手柄', true),
    ],
  },
  {
    slug: 'data-display',
    title: { en: 'Data Display', 'zh-cn': '数据展示' },
    description: {
      en: 'Content, charts, lists, tables, trees, and structured data presentation.',
      'zh-cn': '内容、图表、列表、表格、树及结构化数据展示。',
    },
    components: [
      entry('avatar', '头像', false),
      entry('badge', '徽标', false),
      entry('bubble', '消息气泡', true),
      entry('card', '卡片', false, 'project_card', 'fn project_card()'),
      entry('carousel', '轮播', true),
      entry('chart', '图表', false),
      entry('description_list', '描述列表', false, 'package_details', 'fn package_details()'),
      entry('diff', '差异查看器', true),
      entry('empty', '空状态', false),
      entry('icon', '图标', false),
      entry('inspector', '检查器', true),
      entry('kbd', '键盘按键', false),
      entry('markdown', 'Markdown', false),
      entry('plot', '散点图', false),
      entry('table', '数据表格', true, 'team_table', 'fn team_table()'),
      entry('tag', '标签', true),
      entry('tree', '树', true),
      entry('virtual_list', '虚拟列表', true),
    ],
  },
  {
    slug: 'navigation-and-layout',
    title: { en: 'Navigation & Layout', 'zh-cn': '导航与布局' },
    description: {
      en: 'Navigation controls, panes, menus, and application window structure.',
      'zh-cn': '导航控件、窗格、菜单及应用窗口结构。',
    },
    components: [
      entry('accordion', '手风琴', true),
      entry('breadcrumb', '面包屑', true),
      entry('collapsible', '可折叠区域', true),
      entry('dock', '停靠布局', true),
      entry('group_box', '分组框', false),
      entry('grid', '网格布局', true, 'grid', 'fn grid()'),
      entry('link', '链接', true),
      entry('menu', '菜单', true),
      entry('menu_bar', '菜单栏', true),
      entry('nav_stack', '导航栈', true),
      entry('pagination', '分页', true),
      entry('resizable', '可调整分栏', true, 'h_resizable', 'fn horizontal_split()'),
      entry('separator', '分隔线', false),
      entry('sidebar', '侧边栏', true),
      entry('tabs', '标签页', true),
      entry('toolbar', '工具栏', true),
      entry('window_chrome', '窗口装饰', false),
    ],
  },
  {
    slug: 'overlays-and-feedback',
    title: { en: 'Overlays & Feedback', 'zh-cn': '浮层与反馈' },
    description: {
      en: 'Dialogs, contextual surfaces, loading indicators, notifications, and progress.',
      'zh-cn': '对话框、上下文浮层、加载指示、通知与进度。',
    },
    components: [
      entry('alert', '警告提示', false),
      entry('alert_dialog', '确认对话框', true),
      entry('dialog', '对话框', true),
      entry('drawer', '抽屉', true),
      entry('hover_card', '悬停卡片', true),
      entry('notification', '通知', true),
      entry('popover', '弹出框', true),
      entry('progress', '进度', true),
      entry('shimmer', '微光加载', true),
      entry('skeleton', '骨架屏', false),
      entry('spinner', '加载旋转器', true),
      entry('tooltip', '工具提示', true),
    ],
  },
];

export const componentEntries: Array<ComponentDocEntry & { category: ComponentCategory['slug'] }> =
  componentCategories.flatMap((category) =>
    category.components.map((component) => ({ ...component, category: category.slug })),
  );
