import { expect, test, type Locator, type Page } from '@playwright/test';
import {
  currentSpread,
  resetToFirstSpread,
  stableReaderCanvasSampleChecksum,
} from './reader-page-harness';

// Firefox shows a canvas its own way: the canvas's `zoom` leaves what it holds
// alone. That tells only on a screen whose ratio is not 1, so the reader is
// looked at here on one, as a person sees it.
test.use({ viewport: { width: 1100, height: 760 }, deviceScaleFactor: 1.5 });

const LOAD_TIMEOUT_MS = 90_000;

/** The box around a picture's dark pixels: left, top, right and bottom. */
type Ink = readonly [number, number, number, number];

test('shows its pages at one drawing-buffer pixel per device pixel', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('load-demo-button').click();
  await expect(page.getByTestId('reader-shell')).toHaveAttribute('data-loaded', 'true', {
    timeout: LOAD_TIMEOUT_MS,
  });
  await resetToFirstSpread(page);
  const canvas = page.locator('[data-testid="reader-shell"] canvas').first();

  // Past the plates a book opens with, to pages of text.
  for (let turned = 0; turned < 12; turned += 1) {
    const before = await currentSpread(page);
    await page.keyboard.press('ArrowRight');
    await expect.poll(() => currentSpread(page)).toBe(before + 1);
  }
  await stableReaderCanvasSampleChecksum(page);
  await expectShownAsDrawn(page, canvas);

  await page.setViewportSize({ width: 901, height: 703 });
  await stableReaderCanvasSampleChecksum(page);
  await expectShownAsDrawn(page, canvas);
});

/** What the screen shows of the canvas is what was drawn for it, neither scaled nor cut off. */
async function expectShownAsDrawn(page: Page, canvas: Locator): Promise<void> {
  const shown = await inkOfPicture(page, (await canvas.screenshot()).toString('base64'));
  const drawn = await canvas.evaluate((element: HTMLCanvasElement) => {
    const rect = element.getBoundingClientRect();
    const width = Math.round(rect.width * devicePixelRatio);
    const height = Math.round(rect.height * devicePixelRatio);
    const copy = document.createElement('canvas');
    copy.width = width;
    copy.height = height;
    copy
      .getContext('2d')
      ?.drawImage(element, 0, element.height - height, width, height, 0, 0, width, height);
    return copy.toDataURL('image/png').split(',')[1] ?? '';
  });
  const expected = await inkOfPicture(page, drawn);
  expect(expected[2] - expected[0]).toBeGreaterThan(200);
  // A box at a fraction of a device pixel is caught a pixel off.
  for (const [index, edge] of expected.entries()) {
    expect(Math.abs((shown[index] ?? 0) - edge)).toBeLessThanOrEqual(2);
  }
}

async function inkOfPicture(page: Page, base64: string): Promise<Ink> {
  return page.evaluate(async (data): Promise<Ink> => {
    const response = await fetch(`data:image/png;base64,${data}`);
    const bitmap = await createImageBitmap(await response.blob());
    const canvas = document.createElement('canvas');
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    const context = canvas.getContext('2d');
    if (!context) throw new Error('No 2D context to read the picture with');
    context.drawImage(bitmap, 0, 0);
    const { data: pixels } = context.getImageData(0, 0, canvas.width, canvas.height);
    let [left, top, right, bottom] = [canvas.width, canvas.height, 0, 0];
    for (let index = 0; index < pixels.length; index += 4) {
      const alpha = pixels[index + 3] ?? 0;
      if (alpha < 128 || (pixels[index] ?? 0) > 96) continue;
      const x = (index / 4) % canvas.width;
      const y = Math.floor(index / 4 / canvas.width);
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y);
    }
    return [left, top, right, bottom];
  }, base64);
}
