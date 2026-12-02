import { chromium, expect } from '@playwright/test';
import { mkdir, readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { SHOWCASE_SLIDES, getSceneOpenWidget, screenshotPath } from './showcase-scenes.mjs';
import { CAPTURE_TIME, captureTimezone, createShowcaseFixture, createFixtureBackend } from './showcase-fixtures.mjs';

const assets = fileURLToPath(new URL('../assets/', import.meta.url));
const url = process.env.NOWLY_CAPTURE_URL ?? 'http://127.0.0.1:1420';

async function assertSceneReady(page, fixture) {
  await expect(page.getByTestId('module-grid')).toBeVisible();
  await expect(page.getByTestId('module-frame')).toHaveCount(fixture.layout.length);
  for (const { id } of fixture.layout) {
    const frame = page.locator(`[data-widget-id="${id}"]`);
    await expect(frame).toBeVisible();
    if (id === 'calendar') {
      await expect(frame.getByText(fixture.events[7].title, { exact: true }).first()).toBeVisible();
    } else if (id === 'matrix') {
      await expect(frame.getByTestId('quadrant-scroll')).toHaveCount(4);
      for (const priority of [...new Set(fixture.taskWorkspace.tasks.map(task => task.priority))]) {
        const task = fixture.taskWorkspace.tasks.find(task => task.priority === priority && !task.completed);
        await expect(frame.getByText(task.title, { exact: true }).first()).toBeVisible();
      }
    } else if (id === 'kanban') {
      for (const lane of fixture.taskWorkspace.lanes) {
        await expect(frame.getByText(lane.name, { exact: true }).first()).toBeVisible();
        const card = fixture.taskWorkspace.tasks.find(task => task.laneId === lane.id);
        await expect(frame.getByText(card.title, { exact: true }).first()).toBeVisible();
      }
    } else if (id === 'notes') {
      // Notes derive their visible title from the first line of the rich-text body.
      const firstLine = fixture.notes[0].content.split(/\r?\n/).map(line => line.trim()).find(Boolean);
      await expect(frame.getByText(firstLine, { exact: true }).first()).toBeVisible();
      await expect(frame.getByTestId('notes-scroll')).toBeVisible();
    } else if (id === 'time') {
      await expect(frame.getByTestId('time-module')).toHaveAttribute('data-display-content', fixture.timeSettings.displayContent);
      if (fixture.sceneId === 'focus') {
        await expect(frame.getByRole('timer')).toHaveText('18:42');
        const pauseLabel = fixture.language === 'en' ? 'Pause' : fixture.language === 'fa' ? 'توقف' : '暂停';
        await expect(frame.getByRole('button', { name: pauseLabel, exact: true })).toBeVisible();
      } else {
        await expect(frame.getByTestId('time-clock')).toHaveCount(3);
        for (const clock of fixture.timeSettings.clocks) await expect(frame.getByText(clock.label, { exact: true })).toBeVisible();
      }
    } else if (id === 'stickers') {
      for (const object of fixture.stickerBoard.objects.filter(object => object.kind === 'text')) await expect(frame.getByText(object.text, { exact: true }).first()).toBeVisible();
      const logo = frame.locator('img');
      await expect(logo).toHaveCount(1);
      await expect.poll(() => logo.evaluate(image => image.complete && image.naturalWidth > 0)).toBe(true);
    } else if (id === 'plants') {
      await expect(frame.getByTestId('plants-scroll')).toBeVisible();
      await expect(frame.getByText(fixture.plants[0].name, { exact: true }).first()).toBeVisible();
    } else if (id === 'library') {
      await expect(frame.locator('[data-testid="book-spotlight"], [data-testid="library-tile"]').first()).toBeVisible();
    } else if (id === 'lessons') {
      await expect(frame.locator('.lessons-board, [data-testid="lessons-tile"]').first()).toBeVisible();
    } else if (id === 'finance') {
      await expect(frame.locator('.finance-board, [data-testid="finance-tile"]').first()).toBeVisible();
    } else if (id === 'phonebook') {
      await expect(frame.getByTestId('phonebook-tile')).toBeVisible();
    } else if (id === 'meetings') {
      await expect(frame.getByTestId('meetings-tile')).toBeVisible();
    }
  }
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem('nowly.language'))).toBe(fixture.language);
  if (fixture.language === 'en') expect(await page.locator('body').innerText()).not.toMatch(/[\u3400-\u9fff]/);
  if (fixture.language === 'fa') {
    expect(await page.locator('body').innerText()).not.toMatch(/[\u3400-\u9fff]/);
    expect(await page.evaluate(() => document.documentElement.dir)).toBe('rtl');
  }
  await page.evaluate(() => document.fonts.ready);
}

// Allow pointing at an already-installed Chromium build when the bundled
// headless shell is unavailable (offline or restricted networks).
const executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE;
const browser = await chromium.launch(executablePath ? { executablePath } : {});
const ALL_LANGUAGES = ['zh', 'en', 'fa'];
const languages = (process.env.NOWLY_CAPTURE_LANGUAGES ?? ALL_LANGUAGES.join(','))
  .split(',').map((value) => value.trim()).filter((value) => ALL_LANGUAGES.includes(value));
const sceneIds = (process.env.NOWLY_CAPTURE_SCENES ?? SHOWCASE_SLIDES.map(([id]) => id).join(','))
  .split(',').map((value) => value.trim()).filter(Boolean);
try {
  for (const language of languages) {
    await mkdir(path.join(assets, 'screenshots', language), { recursive: true });
    for (const sceneId of sceneIds) {
      const fixture = createShowcaseFixture(sceneId, language);
      fixture.logoBytes = [...await readFile(new URL('../../public/logo.png', import.meta.url))];
      const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, locale: language === 'zh' ? 'zh-CN' : language === 'fa' ? 'fa-IR' : 'en-US', timezoneId: captureTimezone(language), colorScheme: 'light', reducedMotion: 'reduce' });
      const errors = [];
      try {
        // Only the local application and its bundled resources may load.
        const origin = new URL(url).origin;
        await context.route('**/*', route => new URL(route.request().url()).origin === origin ? route.continue() : route.abort());
        await context.addInitScript(({ fixture, backendSource }) => {
          localStorage.clear();
          localStorage.setItem('nowly:onboarding-seen', 'true');
          localStorage.setItem('nowly.language', fixture.language);
          localStorage.setItem('nowly:notes-view', 'board');
          const backend = (0, eval)(`(${backendSource})`)(fixture);
          let callbackId = 0;
          Object.defineProperty(window, '__TAURI_INTERNALS__', { value: {
            invoke: async (command, args) => {
              try { return await backend(command, args); }
              catch (error) { window.__showcaseIpcErrors.push(error.message); throw error; }
            },
            transformCallback: (callback, once = false) => {
              const id = ++callbackId;
              window[`_${id}`] = payload => { if (once) delete window[`_${id}`]; callback(payload); };
              return id;
            },
            unregisterCallback: id => { delete window[`_${id}`]; }
          } });
          window.__showcaseIpcErrors = [];
          Object.defineProperty(window, '__TAURI_EVENT_PLUGIN_INTERNALS__', { value: { unregisterListener: () => {} } });
        }, { fixture, backendSource: createFixtureBackend.toString() });
        const page = await context.newPage();
        page.on('pageerror', error => errors.push(error.message));
        await page.clock.setFixedTime(new Date(CAPTURE_TIME));
        await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 60000 });
        await assertSceneReady(page, fixture);
        const openWidget = getSceneOpenWidget(sceneId);
        if (openWidget) {
          const frame = page.locator(`[data-widget-id="${openWidget}"]`);
          await frame.locator('button').first().click();
          await expect(page.getByRole('dialog')).toBeVisible();
          if (openWidget === 'phonebook') {
            await expect(page.getByTestId('phonebook-scroll')).toBeVisible();
            // The directory is filled with fictional demo rows; phone numbers,
            // extensions, e-mail addresses and birthdays are blurred anyway so
            // no personal-looking field is legible in the published README.
            await page.addStyleTag({
              content: '.phonebook-row__phone,.phonebook-row__extension,.phonebook-row__birthday,.phonebook-row__note{filter:blur(4px);user-select:none}'
            });
            await expect
              .poll(() => page.locator('.phonebook-row__phone').first().evaluate((element) => getComputedStyle(element).filter))
              .toContain('blur');
          } else if (openWidget === 'meetings') {
            await expect(page.locator('.meetings-list')).toBeVisible();
          }
          await page.waitForTimeout(250);
        }
        errors.push(...await page.evaluate(() => window.__showcaseIpcErrors));
        if (errors.length) throw new Error(errors.join('\n'));
        await page.mouse.move(0, 0);
        const destination = path.join(assets, screenshotPath(sceneId, language));
        await page.screenshot({ path: destination, fullPage: true, animations: 'disabled' });
        console.log(`Captured ${language}/${sceneId} -> ${destination}`);
      } catch (error) {
        const alerts = await Promise.all(context.pages().map(page => page.getByRole('alert').allTextContents().catch(() => [])));
        throw new Error(`Showcase capture failed [${language}/${sceneId}] at ${url}: ${error.message}\nAlerts: ${alerts.flat().join('; ') || '(none)'}${errors.length ? `\nApp errors: ${errors.join('; ')}` : ''}`, { cause: error });
      } finally {
        await context.close();
      }
    }
  }
} finally {
  await browser.close();
}
