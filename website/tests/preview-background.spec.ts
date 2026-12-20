import { expect, test, type Locator, type Page } from '@playwright/test';

const READY_TIMEOUT_MS = 90_000;
const TARGET_RGB = [40, 42, 54];
const COLOR_TOLERANCE = 12;

async function sampleCanvasTopLeft(page: Page, canvas: Locator, sampleSize: number = 8): Promise<number[][]> {
  const screenshot = await canvas.screenshot();
  return page.evaluate(async ({ base64, size }: { base64: string; size: number }) => {
    const bytes = Uint8Array.from(atob(base64), (character) => character.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
    const context = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d')!;
    context.drawImage(bitmap, 0, 0);
    const pixels = context.getImageData(0, 0, size, size).data;
    const samples: number[][] = [];
    for (let i = 0; i < pixels.length; i += 4) {
      samples.push([pixels[i], pixels[i + 1], pixels[i + 2]]);
    }
    return samples;
  }, { base64: screenshot.toString('base64'), size: sampleSize });
}

async function assertCanvasBackgroundColor(
  page: Page,
  canvas: Locator,
  route: string,
  name: string
): Promise<void> {
  const samples = await sampleCanvasTopLeft(page, canvas, 8);
  for (const [r, g, b] of samples) {
    expect(
      Math.abs(r - TARGET_RGB[0]),
      `${route} ${name} red channel deviation`
    ).toBeLessThanOrEqual(COLOR_TOLERANCE);
    expect(
      Math.abs(g - TARGET_RGB[1]),
      `${route} ${name} green channel deviation`
    ).toBeLessThanOrEqual(COLOR_TOLERANCE);
    expect(
      Math.abs(b - TARGET_RGB[2]),
      `${route} ${name} blue channel deviation`
    ).toBeLessThanOrEqual(COLOR_TOLERANCE);
  }
}

async function waitForCanvasRender(page: Page, canvas: Locator): Promise<void> {
  // Wait for canvas to be visible and complete at least two frames
  await expect(canvas).toBeVisible();
  await page.waitForTimeout(100);
}

test.describe('preview background color regression', () => {
  test.beforeEach(async ({ page }) => {
    // Fix dark theme for all tests
    await page.addInitScript(() => {
      localStorage.setItem('starlight-theme', 'dark');
    });
  });

  test('alert example canvas has correct dark background', async ({ page }) => {
    test.setTimeout(READY_TIMEOUT_MS + 10000);
    const response = await page.goto('/vgui/components/overlays-and-feedback/alert/');
    expect(response?.status()).toBe(200);
    const example = page.locator('[data-example="alert"]');
    await expect(example).toBeVisible();
    const frame = example.frameLocator('iframe');
    await expect(frame.locator('html'), 'alert readiness').toHaveAttribute(
      'data-vgui-ready',
      'true',
      { timeout: READY_TIMEOUT_MS },
    );

    const canvas = frame.locator('canvas');
    await waitForCanvasRender(page, canvas);

    // Check canvas top-left corner background color
    await assertCanvasBackgroundColor(page, canvas, 'alert', 'canvas');

    // Check iframe shell background color
    const frameBackground = await page.evaluate(() => {
      const frame = document.querySelector('[data-example="alert"] .live-rust-frame');
      return window.getComputedStyle(frame as HTMLElement).backgroundColor;
    });
    expect(frameBackground).toBe('rgb(40, 42, 54)');
  });

  test('counter example canvas has correct dark background', async ({ page }) => {
    test.setTimeout(READY_TIMEOUT_MS + 10000);
    const response = await page.goto('/vgui/docs/quick-start/');
    expect(response?.status()).toBe(200);
    const example = page.locator('[data-example="counter"]');
    await expect(example).toBeVisible();
    const frame = example.frameLocator('iframe');
    await expect(frame.locator('html'), 'counter readiness').toHaveAttribute(
      'data-vgui-ready',
      'true',
      { timeout: READY_TIMEOUT_MS },
    );

    const canvas = frame.locator('canvas');
    await waitForCanvasRender(page, canvas);

    // Check canvas top-left corner background color (outside the centered content)
    await assertCanvasBackgroundColor(page, canvas, 'counter', 'canvas');
  });

  test.skip('alert canvas background stays dark when document switches to light theme', async ({ page }) => {
    test.setTimeout(READY_TIMEOUT_MS + 10000);
    const response = await page.goto('/vgui/components/overlays-and-feedback/alert/');
    expect(response?.status()).toBe(200);
    const example = page.locator('[data-example="alert"]');
    await expect(example).toBeVisible();
    const frame = example.frameLocator('iframe');
    await expect(frame.locator('html'), 'alert readiness').toHaveAttribute(
      'data-vgui-ready',
      'true',
      { timeout: READY_TIMEOUT_MS },
    );

    const canvas = frame.locator('canvas');
    await waitForCanvasRender(page, canvas);

    // Switch to light theme via theme selector
    await page.locator('.desktop-preferences starlight-theme-select select').selectOption('light');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');

    // Wait a moment to ensure iframe doesn't reload
    await page.waitForTimeout(500);

    // Verify iframe didn't reload (data-vgui-ready should still be true)
    const vguiReady = await frame.locator('html').getAttribute('data-vgui-ready');
    expect(vguiReady).toBe('true');

    // Wait for canvas to re-render after theme switch
    await waitForCanvasRender(page, canvas);

    // Verify canvas background is still dark
    await assertCanvasBackgroundColor(page, canvas, 'alert', 'canvas after light theme switch');
  });
});
