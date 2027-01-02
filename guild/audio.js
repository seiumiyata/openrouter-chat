(function (root) {
  'use strict';

  const LS_KEY = 'guild98_sfx_enabled';
  let ctx = null;
  let enabled = true;
  try {
    const saved = localStorage.getItem(LS_KEY);
    if (saved === '0') enabled = false;
  } catch {}

  function ensureCtx() {
    if (!enabled) return null;
    if (!ctx) {
      const AC = root.AudioContext || root.webkitAudioContext;
      if (!AC) return null;
      ctx = new AC();
    }
    if (ctx.state === 'suspended') {
      ctx.resume().catch(() => {});
    }
    return ctx;
  }

  function tone(freq, dur, type = 'sine', vol = 0.08, delay = 0, freqEnd = null) {
    const ac = ensureCtx();
    if (!ac) return;
    const now = ac.currentTime + delay;
    const osc = ac.createOscillator();
    const gain = ac.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, now);
    if (freqEnd != null) {
      osc.frequency.exponentialRampToValueAtTime(Math.max(40, freqEnd), now + dur);
    }
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.linearRampToValueAtTime(vol, now + 0.012);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + dur);
    osc.connect(gain);
    gain.connect(ac.destination);
    osc.start(now);
    osc.stop(now + dur + 0.02);
  }

  const SFX = {
    isEnabled() {
      return enabled;
    },
    toggle() {
      enabled = !enabled;
      try { localStorage.setItem(LS_KEY, enabled ? '1' : '0'); } catch {}
      if (enabled) SFX.click();
      return enabled;
    },
    click() {
      tone(660, 0.06, 'triangle', 0.06, 0, 780);
    },
    assign() {
      tone(520, 0.07, 'triangle', 0.07, 0, 660);
      tone(784, 0.09, 'sine', 0.06, 0.05);
    },
    turn() {
      tone(392, 0.09, 'triangle', 0.06, 0);
      tone(494, 0.09, 'triangle', 0.06, 0.07);
      tone(587, 0.14, 'sine', 0.07, 0.14);
    },
    success() {
      tone(523.25, 0.11, 'triangle', 0.07, 0);
      tone(659.25, 0.11, 'triangle', 0.07, 0.06);
      tone(783.99, 0.22, 'sine', 0.08, 0.12);
    },
    critical() {
      // Radiant arpeggio chord
      tone(523.25, 0.16, 'triangle', 0.08, 0);
      tone(659.25, 0.16, 'triangle', 0.08, 0.05);
      tone(783.99, 0.20, 'triangle', 0.08, 0.10);
      tone(1046.5, 0.36, 'sine', 0.10, 0.15);
      tone(1318.5, 0.30, 'sine', 0.06, 0.22);
    },
    fail() {
      tone(280, 0.16, 'sawtooth', 0.05, 0, 190);
      tone(200, 0.22, 'sawtooth', 0.05, 0.11, 130);
    },
    ringi() {
      tone(440, 0.09, 'sine', 0.07, 0);
      tone(554.37, 0.16, 'sine', 0.07, 0.08);
    },
    levelup() {
      tone(440, 0.11, 'triangle', 0.08, 0);
      tone(554.37, 0.11, 'triangle', 0.08, 0.07);
      tone(659.25, 0.13, 'triangle', 0.08, 0.14);
      tone(880, 0.42, 'sine', 0.10, 0.21);
      tone(1108.7, 0.36, 'sine', 0.06, 0.28);
    },
  };

  root.GUILD_AUDIO = SFX;
})(typeof window !== 'undefined' ? window : globalThis);
