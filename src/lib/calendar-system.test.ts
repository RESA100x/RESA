import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { anniversaryOccurrence, displayMonthDayOf } from './calendar-system';

afterEach(() => setLanguage('zh'));

describe('yearly anniversaries on the display calendar', () => {
  it('celebrates a Persian birthday on the same Jalali day every year', () => {
    setLanguage('fa');
    // 16 Azar 1341 is stored once as 1962-12-07.
    expect(displayMonthDayOf('1962-12-07')).toEqual({ month: 9, day: 16 });
    expect(anniversaryOccurrence('1962-12-07', 1404)).toBe('2025-12-07');
    expect(anniversaryOccurrence('1962-12-07', 1405)).toBe('2026-12-07');
  });

  it('keeps the Gregorian month and day outside Persian', () => {
    setLanguage('zh');
    expect(displayMonthDayOf('1962-12-07')).toEqual({ month: 12, day: 7 });
    expect(anniversaryOccurrence('1962-12-07', 2026)).toBe('2026-12-07');
  });

  it('clamps a leap day to the end of a shorter month', () => {
    setLanguage('zh');
    expect(anniversaryOccurrence('2024-02-29', 2025)).toBe('2025-02-28');
  });

  it('ignores values that are not ISO dates', () => {
    setLanguage('fa');
    expect(anniversaryOccurrence('', 1405)).toBeNull();
    expect(anniversaryOccurrence('16/09/1341', 1405)).toBeNull();
  });
});