import { expect, type Locator, type Page } from '@playwright/test';

const PIXEL_TIMEOUT_MS = 15_000;

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

interface Point {
  x: number;
  y: number;
}
interface Frame extends Buffer {
  frameRegion?: Box;
}


class CanvasHarness {
  readonly page: Page;
  readonly canvas: Locator;

  constructor(page: Page, canvas: Locator) {
    this.page = page;
    this.canvas = canvas;
  }

  async size(): Promise<{ width: number; height: number }> {
    const bounds = await this.bounds();
    return { width: bounds.width, height: bounds.height };
  }

  async bounds(): Promise<Box> {
    await this.canvas.scrollIntoViewIfNeeded();
    const bounds = await this.canvas.boundingBox();
    expect(bounds, 'canvas must have a layout box').not.toBeNull();
    expect(bounds!.width, 'canvas CSS width must be non-zero').toBeGreaterThan(0);
    expect(bounds!.height, 'canvas CSS height must be non-zero').toBeGreaterThan(0);
    return bounds!;
  }


  async centered(width: number, height: number, dy = 0): Promise<Box> {
    const size = await this.size();
    const w = Math.min(width, size.width - 16);
    const h = Math.min(height, size.height - 16);
    return { x: (size.width - w) / 2, y: (size.height - h) / 2 + dy, width: w, height: h };
  }

  async around(point: Point, width: number, height: number): Promise<Box> {
    const size = await this.size();
    const w = Math.min(width, size.width);
    const h = Math.min(height, size.height);
    return {
      x: Math.max(0, Math.min(size.width - w, point.x - w / 2)),
      y: Math.max(0, Math.min(size.height - h, point.y - h / 2)),
      width: w,
      height: h,
    };
  }

  async pixels(region?: Box): Promise<Frame> {
    await this.canvas.evaluate(() => {
      const { promise, resolve } = Promise.withResolvers<void>();
      requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
      return promise;
    });
    let screenshot: Buffer;
    if (!region) {
      screenshot = await this.canvas.screenshot();
    } else {
      const bounds = await this.bounds();
      expect(region.x).toBeGreaterThanOrEqual(0);
      expect(region.y).toBeGreaterThanOrEqual(0);
      expect(region.x + region.width).toBeLessThanOrEqual(bounds.width + 0.01);
      expect(region.y + region.height).toBeLessThanOrEqual(bounds.height + 0.01);
      screenshot = await this.page.screenshot({
        clip: {
          x: bounds.x + region.x,
          y: bounds.y + region.y,
          width: region.width,
          height: region.height,
        },
      });
    }
    return Object.assign(screenshot, { frameRegion: region ? { ...region } : undefined });
  }

  async changed(before: Frame, region?: Box): Promise<Frame> {
    const target = region ?? before.frameRegion;
    let latest = before;
    await expect
      .poll(
        async () => {
          latest = await this.pixels(target);
          return latest.equals(before);
        },
        {
          timeout: PIXEL_TIMEOUT_MS,
          intervals: [100, 250, 500, 1_000],
          message: 'the targeted canvas region should repaint after the interaction',
        },
      )
      .toBe(false);
    return latest;
  }

  async waitForContent(): Promise<void> {
    await expect
      .poll(
        async () => {
          const screenshot = await this.canvas.screenshot();
          return this.page.evaluate(async (base64) => {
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
        },
        { timeout: 15_000, message: 'canvas should contain visible component pixels' },
      )
      .toBeGreaterThan(20);
  }

  async unchanged(region: Box, delay = 350): Promise<void> {
    const before = await this.pixels(region);
    await this.page.waitForTimeout(delay);
    expect((await this.pixels(region)).equals(before), 'region should remain unchanged').toBe(true);
  }

  async move(point: Point): Promise<Box> {
    const bounds = await this.bounds();
    expect(point.x).toBeGreaterThanOrEqual(0);
    expect(point.x).toBeLessThanOrEqual(bounds.width);
    expect(point.y).toBeGreaterThanOrEqual(0);
    expect(point.y).toBeLessThanOrEqual(bounds.height);
    await this.page.mouse.move(bounds.x + point.x, bounds.y + point.y, { steps: 4 });
    return bounds;
  }

  async click(
    point: Point,
    region?: Box,
    options: { button?: 'left' | 'right'; clickCount?: number; delay?: number } = {},
  ): Promise<Buffer> {
    const bounds = await this.move(point);
    const before = await this.pixels(region);
    await this.page.mouse.click(bounds.x + point.x, bounds.y + point.y, {
      button: options.button ?? 'left',
      clickCount: options.clickCount ?? 1,
      delay: options.delay ?? 60,
    });
    return this.changed(before, region);
  }

  async clickUntilStable(point: Point, region: Box): Promise<Buffer> {
    return this.click(point, region);
  }

  async hover(point: Point, region?: Box): Promise<Buffer> {
    const before = await this.pixels(region);
    await this.move(point);
    return this.changed(before, region);
  }

  async leave(region?: Box): Promise<Buffer> {
    const size = await this.size();
    const before = await this.pixels(region);
    await this.move({ x: Math.max(1, size.width - 2), y: Math.max(1, size.height - 2) });
    return this.changed(before, region);
  }

  async key(key: string, before: Buffer, region?: Box): Promise<Buffer> {
    await this.page.keyboard.press(key);
    return this.changed(before, region);
  }

  async type(
    point: Point,
    text: string,
    region: Box,
    options: { selectAll?: boolean; after?: string; delay?: number } = {},
  ): Promise<Buffer> {
    const bounds = await this.move(point);
    const before = await this.pixels(region);
    await this.page.mouse.click(bounds.x + point.x, bounds.y + point.y, { delay: 40 });
    if (options.selectAll !== false) await this.page.keyboard.press('Control+A');
    await this.page.keyboard.type(text, { delay: options.delay ?? 25 });
    if (options.after) await this.page.keyboard.press(options.after);
    return this.changed(before, region);
  }

  async drag(from: Point, to: Point, region?: Box): Promise<Buffer> {
    const bounds = await this.move(from);
    const before = await this.pixels(region);
    await this.page.mouse.down();
    try {
      await this.page.mouse.move(bounds.x + to.x, bounds.y + to.y, { steps: 10 });
      const moved = await this.changed(before, region);
      await this.page.mouse.up();
      return moved;
    } catch (error) {
      await this.page.mouse.up();
      throw error;
    }
  }

  async wheel(point: Point, deltaY: number, region?: Box): Promise<Buffer> {
    const bounds = await this.move(point);
    const before = await this.pixels(region);
    await this.page.mouse.wheel(0, deltaY);
    // A wheel event is delivered at the current pointer in the embedded canvas.
    void bounds;
    return this.changed(before, region);
  }

  async wait(ms: number): Promise<void> {
    await this.page.waitForTimeout(ms);
  }
}

function point(x: number, y: number): Point {
  return { x, y };
}

function box(x: number, y: number, width: number, height: number): Box {
  return { x, y, width, height };
}

async function exerciseClickButton(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  await h.click(point(size.width / 2, size.height / 2), await h.around(point(size.width / 2, size.height / 2), 280, 80));
}

async function exerciseLanguageSelect(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const trigger = point(size.width / 2, 32);
  const region = box(16, 16, size.width - 32, Math.min(260, size.height - 32));
  const triggerRegion = box(28, 16, Math.min(220, size.width - 56), 32);
  const initialTrigger = await h.pixels(triggerRegion);
  const opened = await h.click(trigger, region);
  await h.page.keyboard.press('ArrowDown');
  const highlighted = await h.changed(opened, region);
  await h.page.keyboard.press('Enter');
  await h.changed(highlighted, region);
  await expect
    .poll(async () => (await h.pixels(triggerRegion)).equals(initialTrigger), {
      timeout: PIXEL_TIMEOUT_MS,
      message: 'select trigger should change from Rust to TypeScript',
    })
    .toBe(false);

  // Reopen and use the clear control at the right edge of the trigger.
  const reopened = await h.click(trigger, region);
  await h.click(point(size.width - 40, 32), region);
  await h.changed(reopened, region);
}

async function exerciseTeamTable(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const tableLeft = (size.width - 314) / 2 + 16;
  const tableTop = (size.height - 188) / 2 + 48;
  await h.click(
    point(tableLeft + 60, tableTop + 48),
    box(tableLeft, tableTop + 33, 280, 30),
  );
  await h.click(
    point(tableLeft + 60, tableTop + 16),
    box(tableLeft, tableTop, 120, 33),
  );
}

async function exercisePagination(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const navLeft = (size.width - 320) / 2;
  await h.click(
    point(navLeft + 304, size.height / 2),
    box(navLeft + 36, (size.height - 32) / 2, 252, 32),
  );
}

async function exerciseTabs(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  await h.click(
    point(size.width / 2 - 75, size.height / 2 - 22),
    await h.around(point(size.width / 2, size.height / 2 - 20), 360, 100),
  );
}

async function exerciseHorizontalResizable(h: CanvasHarness): Promise<void> {
  const region = await h.centered(320, 320);
  await h.drag(
    point(region.x + 123, region.y + region.height / 2),
    point(region.x + 187, region.y + region.height / 2),
    region,
  );
}

async function exerciseDialog(h: CanvasHarness): Promise<void> {
  const trigger = point(90, 88);
  const opened = await h.click(trigger, box(16, 60, 220, 54));
  const modal = opened;
  await h.page.keyboard.press('Tab');
  await h.page.keyboard.press('Enter');
  await h.changed(modal);
  const reopened = await h.click(trigger, box(16, 60, 220, 54));
  await h.page.keyboard.press('Escape');
  await h.changed(reopened);
}

async function exercisePopover(h: CanvasHarness): Promise<void> {
  const trigger = point(120, 78);
  const opened = await h.click(trigger, box(16, 60, 260, 44));
  await h.changed(opened, box(24, 100, 260, 110));
  await h.click(trigger, box(24, 100, 260, 110));
}

async function exerciseProgress(h: CanvasHarness): Promise<void> {
  const track = box(24, 60, Math.min(448, (await h.size()).width - 48), 20);
  await h.click(point(150, 128), track);
}

function centeredColumn(size: { width: number; height: number }, width: number, totalHeight: number) {
  const x = (size.width - width) / 2;
  const top = (size.height - totalHeight) / 2;
  return {
    x,
    top,
    row(offset: number, height: number, inset = 0) {
      return {
        point: point(x + width / 2, top + offset + height / 2),
        region: box(x + inset, top + offset, width - inset * 2, height),
      };
    },
  };
}

async function exerciseAttachment(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 340, 270);
  await h.click(point(col.x + 266, col.top + 22), col.row(0, 50).region);
}

async function exerciseButtonGroup(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 260, 126);
  const whole = box(col.x - 30, col.top, 320, 126);
  await h.click(point(size.width / 2 - 60, size.height / 2 - 20), whole);
}

async function exerciseCalendar(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 248, 272);
  const whole = box(col.x, col.top, 248, 230);
  await h.click(point(col.x + 224, col.top + 24), box(col.x + 200, col.top, 48, 32));
  await h.click(point(col.x + 28, col.top + 84), whole);
}

async function exerciseCheckbox(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 320, 158);
  await h.click(point(col.x + 8, col.top + 9), col.row(0, 24).region);
  await h.click(point(col.x + 8, col.top + 43), col.row(34, 24).region);
}

async function exerciseClipboard(h: CanvasHarness): Promise<void> {
  const origin = new URL(h.page.url()).origin;
  await h.page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin });
  const size = await h.size();
  const col = centeredColumn(size, 260, 72);
  await h.click(col.row(0, 36).point, box(col.x - 40, col.top - 4, 340, 70));
}

async function exerciseCombobox(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 240, 72);
  const field = col.row(0, 36);
  const region = box(col.x, col.top, 240, 130);
  await h.type(field.point, 'Al', region);
  await h.click(point(field.point.x, col.top + 58), box(col.x, col.top + 40, 240, 70));
}

async function exerciseCommandPalette(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const paletteBounds = await h.move(point(size.width / 2, size.height / 2));
  await h.page.mouse.click(paletteBounds.x + size.width / 2, paletteBounds.y + size.height / 2);
  const before = await h.pixels();
  await h.page.keyboard.press('Control+K');
  const opened = await h.changed(before);
  await h.page.keyboard.type('e', { delay: 40 });
  await h.wait(200);
  await h.page.keyboard.press('ArrowDown');
  await h.page.keyboard.press('Enter');
  await h.changed(opened, box(size.width / 2 - 180, size.height / 2 - 80, 360, 160));
}

async function exerciseDatePicker(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 248, 68);
  const trigger = point(col.x + 84, col.top + 18);
  await h.click(trigger, box(col.x, col.top, 248, 40));
  const panel = box(col.x, col.top + 40, 248, 230);
  await h.click(point(col.x + 156, col.top + 188), panel);
}

async function exerciseDropdownButton(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 240, 72);
  const trigger = col.row(0, 36);
  await h.click(trigger.point, box(col.x - 40, col.top, 320, 40));
  const menu = box(trigger.point.x - 90, col.top + 36, 200, 80);
  await h.click(point(trigger.point.x, col.top + 58), menu);
}

async function exerciseFormField(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 300, 164);
  const input = point(col.x + 150, col.top + 42);
  const submit = point(col.x + 70, col.top + 110);
  const whole = box(col.x - 30, col.top, 360, 164);
  const bounds = await h.move(submit);
  const before = await h.pixels(whole);
  await h.page.mouse.click(bounds.x + submit.x, bounds.y + submit.y);
  await h.changed(before, whole);
  await h.type(input, 'Ada', whole);
  await h.click(submit, whole);
}

async function exerciseTextField(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 320, 68);
  await h.type(point(col.x + 100, col.top + 18), 'Ada Lovelace', box(col.x, col.top, 320, 68), {
    after: 'Tab',
  });
}

async function exerciseNumberInput(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 240, 108);
  const x = size.width / 2;
  const region = box(x - 80, col.top, 160, 108);
  await h.click(point(x + 57, col.top + 9), region);
  await h.type(point(x - 10, col.top + 18), '42', region, { after: 'Tab' });
  await h.click(point(x + 57, col.top + 9), region);
}

async function exerciseOtpInput(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 240, 120);
  for (let index = 0; index < 4; index += 1) {
    const x = size.width / 2 - 72 + index * 48;
    await h.type(point(x, col.top + 22), String(index + 1), box(size.width / 2 - 125, col.top, 250, 72), {
      selectAll: false,
    });
  }
}

async function exerciseQuestionnaire(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 340, 190);
  const input = point(col.x + 170, col.top + 78);
  const next = point(col.x + 286, col.top + 123);
  const whole = box(col.x - 20, col.top, 380, 190);
  const bounds = await h.move(next);
  const before = await h.pixels(whole);
  await h.page.mouse.click(bounds.x + next.x, bounds.y + next.y);
  await h.wait(150);
  expect((await h.pixels(whole)).equals(before), 'empty required answer cannot advance').toBe(true);
  await h.type(input, 'Ada', whole);
  await h.click(next, whole);
  await h.type(input, 'Platform', whole);
}

async function exerciseRadio(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 300, 186);
  const whole = box(col.x, col.top, 300, 186);
  await h.click(point(col.x + 70, col.top + 29), whole);
  const before = await h.pixels(whole);
  await h.page.keyboard.press('ArrowDown');
  await h.changed(before, whole);
}

async function exerciseRating(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 220, 130);
  await h.click(point(size.width / 2 + 20, col.top + 10), box(size.width / 2 - 90, col.top - 10, 180, 42));
}

async function exerciseSetting(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 340, 219);
  await h.click(point(col.x + 308, col.top + 64), box(col.x, col.top + 36, 340, 58));
  await h.click(point(col.x + 80, col.top + 145), box(col.x, col.top + 112, 340, 80));
}

async function exerciseSlider(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 340, 92);
  const region = box(col.x, col.top - 4, 340, 56);
  await h.drag(point(col.x + 70, col.top + 10), point(col.x + 280, col.top + 10), region);
  const before = await h.pixels(region);
  await h.page.keyboard.press('ArrowRight');
  await h.changed(before, region);
}

async function exerciseSwitch(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  await h.click(point(size.width / 2 - 55, size.height / 2), await h.around(point(size.width / 2, size.height / 2), 250, 70));
}

async function exerciseTimeField(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 180, 108);
  const whole = box(size.width / 2 - 90, col.top, 180, 108);
  for (const [index, value] of ['12', '30', '45'].entries()) {
    await h.type(point(size.width / 2 - 48 + index * 48, col.top + 18), value, whole);
  }
}

async function exerciseToggle(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 220, 72);
  await h.click(point(size.width / 2, col.top + 18), col.row(0, 36).region);
}

async function exerciseToggleGroup(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 300, 148);
  await h.click(point(size.width / 2 - 20, col.top + 18), box(col.x, col.top, 300, 64));
  await h.click(point(size.width / 2 - 83, col.top + 102), box(col.x, col.top + 84, 300, 64));
}

async function exerciseTouchSelection(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 240, 92);
  const region = box(col.x, col.top - 8, 340, 60);
  await h.drag(point(col.x + 18, col.top + 20), point(col.x + 54, col.top + 20), region);
}

async function exerciseBubble(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, Math.min(448, size.width - 32), 248);
  const region = box(col.x, col.top + 24, Math.min(448, size.width - 32), 224);
  await h.wheel(point(size.width / 2, col.top + 136), 520, region);
}

async function exerciseCarousel(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const width = Math.min(448, size.width - 32);
  const col = centeredColumn(size, width, 277);
  await h.click(point(col.x + width - 22, col.top + 94), box(col.x, col.top, width, 180));
  await h.click(point(col.x + width / 2 + 12, col.top + 148), box(col.x, col.top, width, 180));
  const auto = box(col.x, col.top + 221, width, 56);
  const before = await h.pixels(auto);
  await h.changed(before, auto);
}

async function exerciseDiff(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const width = Math.min(672, size.width - 32);
  const x = (size.width - width) / 2 + 4;
  const top = Math.max(20, (size.height - 235) / 2);
  await h.click(point(x + width - 56, top + 43), box(x, top + 28, width, 30));
}

async function exerciseInspector(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const width = Math.min(420, size.width - 32);
  const col = centeredColumn(size, width, 163);
  const filter = point(col.x + 100, col.top + 52);
  const whole = box(col.x, col.top, width, 250);
  await h.type(filter, 'ProjectRow', whole);
  await h.type(filter, '', whole, { after: 'Backspace' });
  await h.click(point(col.x + 19, col.top + 95), whole);
}

async function exerciseCodeEditor(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const width = Math.min(448, size.width - 32);
  const col = centeredColumn(size, width, 240);
  const editor = box(col.x, col.top, width, 240);
  await h.type(point(col.x + 100, col.top + 34), 'fn browser_edit() {}', editor);
}

async function exerciseTable(h: CanvasHarness): Promise<void> {
  await exerciseTeamTable(h);
}

async function exerciseTag(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, Math.min(320, size.width - 32), 139);
  const whole = box(col.x, col.top, 320, 158);
  await h.click(point(col.x + 48, col.top + 40), whole);
}

async function exerciseTree(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const top = (size.height - 84) / 2;
  const x = (size.width - 288) / 2;
  const whole = box(x, top - 30, 288, 150);
  await h.click(point(x + 16, top + 41), whole);
  await h.click(point(x + 28, top + 54), whole);
  await h.click(point(x + 80, top + 67), whole);
}

async function exerciseVirtualList(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const width = Math.min(320, size.width - 32);
  const col = centeredColumn(size, width, 381);
  const vertical = box(col.x, col.top + 24, width, 192);
  await h.wheel(point(size.width / 2, col.top + 120), 640, vertical);
  const horizontal = box(col.x, col.top + 248, width, 120);
  const before = await h.pixels(horizontal);
  const bounds = await h.move(point(size.width / 2, col.top + 308));
  await h.page.mouse.wheel(480, 0);
  void bounds;
  await h.changed(before, horizontal);
}

async function exerciseAccordion(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 380, 240);
  const whole = box(col.x, col.top, 380, 240);
  await h.click(point(col.x + 190, col.top + 61), whole);
  await h.click(point(col.x + 190, col.top + 61), whole);
}

async function exerciseBreadcrumb(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 340, 56);
  await h.click(point(col.x + 22, col.top + 10), box(col.x, col.top, 160, 56));
}

async function exerciseCollapsible(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 360, 170);
  const whole = box(col.x, col.top, 360, 170);
  await h.click(point(size.width / 2, col.top + 18), whole);
  await h.click(point(size.width / 2, col.top + 18), whole);
}

async function exerciseMultiSelect(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 360, 104);
  const region = box(col.x, col.top, 360, Math.min(300, size.height - col.top));
  await h.click(point(col.x + 150, col.top + 52), region);
  await h.click(point(col.x + 90, col.top + 116), region);
  await h.key('Escape', await h.pixels(region), region);
}

async function exerciseGrid(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 720, 220);
  const region = box(0, 0, size.width, size.height);
  await h.drag(point(col.x + 100, col.top + 90), point(col.x + 190, col.top + 90), region);
}

async function exerciseDock(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 420, 260);
  const whole = box(col.x, col.top, 420, 260);
  await h.click(point(col.x + 162, col.top + 15), whole);
  await h.drag(point(col.x + 273, col.top + 120), point(col.x + 325, col.top + 120), whole);
}

async function exerciseLink(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 340, 60);
  const readout = box(col.x, col.top, 340, 60);
  const initial = await h.pixels(readout);
  await h.page.keyboard.press('Tab');
  await h.page.keyboard.press('Enter');
  await h.changed(initial, readout);
  await h.click(point(col.x + 60, col.top + 10), readout);
}

async function exerciseMenu(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 340, 206);
  const trigger = point(col.x + 70, col.top + 18);
  await h.click(trigger, box(col.x, col.top, 340, 36));
  await h.click(point(col.x + 80, col.top + 51), box(col.x, col.top + 36, 180, 70));
  const context = point(col.x + 170, col.top + 111);
  await h.click(context, box(col.x, col.top + 56, 340, 110), { button: 'right' });
  await h.click(point(context.x + 50, context.y + 20), box(col.x, col.top + 160, 250, 62));
}

async function exerciseMenuBar(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 380, 68);
  await h.click(point(col.x + 26, col.top + 16), box(col.x, col.top, 380, 32));
  await h.click(point(col.x + 70, col.top + 51), box(col.x, col.top + 32, 190, 70));
}

async function exerciseNavStack(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 360, 150);
  const whole = box(col.x, col.top, 360, 150);
  await h.click(point(col.x + 180, col.top + 100), whole);
  await h.click(point(col.x + 180, col.top + 100), whole);
  await h.click(point(col.x + 36, col.top + 18), whole);
  await h.click(point(col.x + 128, col.top + 18), whole);
}

async function exerciseSidebar(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 380, 210);
  const whole = box(col.x, col.top, 380, 210);
  await h.click(point(col.x + 120, col.top + 98), whole);
}

async function exerciseToolbar(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const col = centeredColumn(size, 360, 76);
  await h.click(point(col.x + 34, col.top + 20), box(col.x, col.top, 360, 76));
}

async function exerciseAlertDialog(h: CanvasHarness): Promise<void> {
  await exerciseTopLeftTrigger(h);
}

async function exerciseDrawer(h: CanvasHarness): Promise<void> {
  await exerciseTopLeftTrigger(h);
}

async function exerciseHoverCard(h: CanvasHarness): Promise<void> {
  const trigger = point(100, 74);
  const popup = box(24, 100, 300, 150);
  const before = await h.pixels(popup);
  await h.hover(trigger);
  const opened = await h.changed(before, popup);
  await h.leave(popup);
  await h.changed(opened, popup);
}

async function exerciseNotification(h: CanvasHarness): Promise<void> {
  await h.click(point(100, 74));
  const close = point((await h.size()).width - 36, 38);
  await h.click(close, box((await h.size()).width - 340, 16, 324, 100));
  await h.click(point(100, 122));
  await h.click(point((await h.size()).width - 36, 38));
}

async function exerciseShimmer(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const width = Math.min(448, size.width - 32);
  const col = centeredColumn(size, width, 92);
  const region = box(col.x, col.top + 20, Math.min(360, width), 20);
  const before = await h.pixels(region);
  await h.wait(120);
  await h.changed(before, region);
}

async function exerciseSpinner(h: CanvasHarness): Promise<void> {
  const size = await h.size();
  const region = box(size.width / 2 - 32, size.height / 2 - 40, 64, 64);
  const before = await h.pixels(region);
  await h.wait(80);
  await h.changed(before, region);
}

async function exerciseTooltip(h: CanvasHarness): Promise<void> {
  const trigger = point(100, 78);
  const popup = box(24, 100, 300, 80);
  const before = await h.pixels(popup);
  await h.click(trigger, box(16, 60, 260, 44));
  const opened = await h.changed(before, popup);
  await h.click(trigger, box(16, 60, 260, 44));
  await h.changed(opened, popup);
}

async function exerciseTopLeftTrigger(h: CanvasHarness): Promise<void> {
  const opened = await h.click(point(90, 88));
  await h.page.keyboard.press('Escape');
  await h.changed(opened);
  const reopened = await h.click(point(90, 88));
  await h.page.keyboard.press('Escape');
  await h.changed(reopened);
}

export async function exerciseComponentExample(
  page: Page,
  name: string,
  canvas: Locator,
): Promise<void> {
  const h = new CanvasHarness(page, canvas);
  await h.waitForContent();
  switch (name) {
    case 'attachment': await exerciseAttachment(h); break;
    case 'click_button': await exerciseClickButton(h); break;
    case 'button_group': await exerciseButtonGroup(h); break;
    case 'calendar': await exerciseCalendar(h); break;
    case 'checkbox': await exerciseCheckbox(h); break;
    case 'clipboard': await exerciseClipboard(h); break;
    case 'code_editor': await exerciseCodeEditor(h); break;
    case 'multi_select': await exerciseMultiSelect(h); break;
    case 'grid': await exerciseGrid(h); break;
    case 'combobox': await exerciseCombobox(h); break;
    case 'command_palette': await exerciseCommandPalette(h); break;
    case 'date_picker': await exerciseDatePicker(h); break;
    case 'dropdown_button': await exerciseDropdownButton(h); break;
    case 'form_field': await exerciseFormField(h); break;
    case 'text_field': await exerciseTextField(h); break;
    case 'number_input': await exerciseNumberInput(h); break;
    case 'otp_input': await exerciseOtpInput(h); break;
    case 'questionnaire': await exerciseQuestionnaire(h); break;
    case 'radio': await exerciseRadio(h); break;
    case 'rating': await exerciseRating(h); break;
    case 'language_select': await exerciseLanguageSelect(h); break;
    case 'setting': await exerciseSetting(h); break;
    case 'slider': await exerciseSlider(h); break;
    case 'switch': await exerciseSwitch(h); break;
    case 'time_field': await exerciseTimeField(h); break;
    case 'toggle': await exerciseToggle(h); break;
    case 'toggle_group': await exerciseToggleGroup(h); break;
    case 'touch_selection': await exerciseTouchSelection(h); break;
    case 'bubble': await exerciseBubble(h); break;
    case 'carousel': await exerciseCarousel(h); break;
    case 'diff': await exerciseDiff(h); break;
    case 'inspector': await exerciseInspector(h); break;
    case 'team_table': await exerciseTable(h); break;
    case 'tag': await exerciseTag(h); break;
    case 'tree': await exerciseTree(h); break;
    case 'virtual_list': await exerciseVirtualList(h); break;
    case 'accordion': await exerciseAccordion(h); break;
    case 'breadcrumb': await exerciseBreadcrumb(h); break;
    case 'collapsible': await exerciseCollapsible(h); break;
    case 'dock': await exerciseDock(h); break;
    case 'link': await exerciseLink(h); break;
    case 'menu': await exerciseMenu(h); break;
    case 'menu_bar': await exerciseMenuBar(h); break;
    case 'nav_stack': await exerciseNavStack(h); break;
    case 'pagination': await exercisePagination(h); break;
    case 'h_resizable': await exerciseHorizontalResizable(h); break;
    case 'sidebar': await exerciseSidebar(h); break;
    case 'tabs': await exerciseTabs(h); break;
    case 'toolbar': await exerciseToolbar(h); break;
    case 'alert_dialog': await exerciseAlertDialog(h); break;
    case 'dialog': await exerciseDialog(h); break;
    case 'drawer': await exerciseDrawer(h); break;
    case 'hover_card': await exerciseHoverCard(h); break;
    case 'notification': await exerciseNotification(h); break;
    case 'popover': await exercisePopover(h); break;
    case 'progress': await exerciseProgress(h); break;
    case 'shimmer': await exerciseShimmer(h); break;
    case 'spinner': await exerciseSpinner(h); break;
    case 'tooltip': await exerciseTooltip(h); break;
    default:
      throw new Error(`No canvas interaction case for interactive example "${name}"`);
  }
}
