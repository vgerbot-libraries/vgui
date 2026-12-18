import { mkdir } from 'node:fs/promises';
import { expect, test, type Locator, type Page } from '@playwright/test';
import { componentCategories, type ComponentDocEntry } from '../src/data/components';
import { exerciseComponentExample } from './component-interactions';

test.describe.configure({ mode: 'serial' });

const READY_TIMEOUT_MS = 90_000;
const DESKTOP_VIEWPORT = { width: 1024, height: 900 };
const MOBILE_VIEWPORT = { width: 390, height: 844 };
const visualCaptureDirectory = process.env.COMPONENT_VISUAL_DIR;
if (visualCaptureDirectory) await mkdir(visualCaptureDirectory, { recursive: true });

interface ComponentPageSpec {
  route: string;
  examples: readonly ComponentDocEntry[];
}

const componentPages: readonly ComponentPageSpec[] = [
  {
    route: 'components/',
    examples: [
      {
        slug: 'themed_view',
        title: { en: 'Theme', 'zh-cn': '主题' },
        example: 'themed_view',
        sourceFunction: 'fn themed_view()',
        interactive: false,
      },
    ],
  },
  ...componentCategories.map((category) => ({
    route: `components/${category.slug}/`,
    examples: [],
  })),
  ...componentCategories.flatMap((category) =>
    category.components.map((component) => ({
      route: `components/${category.slug}/${component.slug}/`,
      examples: [component],
    })),
  ),
];

async function canvasInk(page: Page, canvas: Locator): Promise<number> {
  const screenshot = await canvas.screenshot();
  return page.evaluate(async (base64) => {
    const bytes = Uint8Array.from(atob(base64), (character) => character.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
    const context = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d')!;
    context.drawImage(bitmap, 0, 0);
    const pixels = context.getImageData(0, 0, bitmap.width, bitmap.height).data;
    const corner = [pixels[0], pixels[1], pixels[2]];
    let ink = 0;
    for (let y = 12; y < bitmap.height - 12; y += 2) {
      for (let x = 12; x < bitmap.width - 12; x += 2) {
        const index = (y * bitmap.width + x) * 4;
        const distance =
          Math.abs(pixels[index] - corner[0]) +
          Math.abs(pixels[index + 1] - corner[1]) +
          Math.abs(pixels[index + 2] - corner[2]);
        if (distance > 90) ink += 1;
      }
    }
    return ink;
  }, screenshot.toString('base64'));
}

async function assertNonblankCanvas(page: Page, canvas: Locator, route: string, name: string): Promise<void> {
  await canvas.scrollIntoViewIfNeeded();
  const dimensions = await canvas.evaluate((element) => {
    const canvasElement = element as HTMLCanvasElement;
    const bounds = canvasElement.getBoundingClientRect();
    return {
      cssWidth: bounds.width,
      cssHeight: bounds.height,
      bufferWidth: canvasElement.width,
      bufferHeight: canvasElement.height,
    };
  });
  expect(dimensions.cssWidth, `${route} ${name} CSS width`).toBeGreaterThan(0);
  expect(dimensions.cssHeight, `${route} ${name} CSS height`).toBeGreaterThan(0);
  expect(dimensions.bufferWidth, `${route} ${name} buffer width`).toBeGreaterThan(0);
  expect(dimensions.bufferHeight, `${route} ${name} buffer height`).toBeGreaterThan(0);
  await expect
    .poll(() => canvasInk(page, canvas), {
      timeout: 15_000,
      message: `${route} ${name} should render visible component pixels`,
    })
    .toBeGreaterThan(20);
}

async function assertMobilePreview(page: Page, route: string, name: string): Promise<void> {
  const example = page.locator(`[data-example="${name}"]`);
  await example.scrollIntoViewIfNeeded();
  await expect(example.locator('.live-rust-preview'), `${route} ${name} mobile preview`).toBeVisible();
  await expect(example.locator('iframe'), `${route} ${name} mobile iframe`).toBeVisible();
}

for (const componentPage of componentPages) {
  test(`${componentPage.route} keeps bilingual source, previews, interactions, and mobile layout in sync`, async ({
    page,
  }) => {
    test.setTimeout(900_000);

    for (const localePrefix of ['', 'zh-cn/']) {
      const route = `${localePrefix}${componentPage.route}`;
      await page.setViewportSize(DESKTOP_VIEWPORT);
      const response = await page.goto(route);
      expect(response?.status(), route).toBe(200);

      const examples = page.locator('[data-example]');
      await expect(examples, route).toHaveCount(componentPage.examples.length);
      expect(
        await examples.evaluateAll((elements) =>
          elements.map((element) => element.getAttribute('data-example')),
        ),
        `${route} data-example order`,
      ).toEqual(componentPage.examples.map(({ example }) => example));

      for (const { example: name, sourceFunction, interactive } of componentPage.examples) {
        const example = page.locator(`[data-example="${name}"]`);
        await expect(example.locator('.expressive-code'), `${route} ${name} source`).toContainText(
          sourceFunction ?? `fn ${name}()`,
        );
        await expect(example.locator('iframe'), `${route} ${name} iframe`).toHaveAttribute(
          'src',
          `/vgui/wasm/index.html?example=${name}`,
        );

        // Lazy iframes initialize only after their preview approaches the viewport.
        await example.scrollIntoViewIfNeeded();
        const frame = example.frameLocator('iframe');
        const canvas = frame.locator('canvas');
        await expect(frame.locator('html'), `${route} ${name} readiness`).toHaveAttribute(
          'data-vgui-ready',
          'true',
          { timeout: READY_TIMEOUT_MS },
        );
        await assertNonblankCanvas(page, canvas, route, name);

        if (localePrefix === '') {
          if (process.env.CAPTURE_COMPONENT_VISUALS === '1') {
            await canvas.scrollIntoViewIfNeeded();
            await page.waitForTimeout(250);
            await canvas.screenshot({ path: `${visualCaptureDirectory ?? 'test-results/component-visuals'}/${name}.png` });
          }
          if (interactive) await exerciseComponentExample(page, name, canvas);
        }
      }

      await page.setViewportSize(MOBILE_VIEWPORT);
      for (const { example: name } of componentPage.examples) {
        await assertMobilePreview(page, route, name);
      }
      await expect
        .poll(
          () => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
          { message: `${route} must not overflow the 390px document viewport` },
        )
        .toBe(true);
    }
  });
}
