/** @type {import('tailwindcss').Config} */
export default {
  darkMode: 'class',
  content: ['./index.html', './src/**/*.{js,ts,jsx,tsx}'],
  theme: {
    extend: {
      colors: {
        ag: {
          canvas: '#0B0B0C',
          chrome: '#111112',
          surface: '#161618',
          hover: '#1E1E20',
          active: '#242427',
          elevated: '#1C1C1F',
          'border-subtle': 'rgba(255, 255, 255, 0.065)',
          'border-default': 'rgba(255, 255, 255, 0.10)',
          'border-focus': 'rgba(255, 255, 255, 0.22)',
          text: {
            primary: '#E4E4E7',
            secondary: '#A1A1AA',
            muted: '#63636B',
          },
          code: {
            fg: '#8AB4F8',
            bg: 'rgba(138, 180, 248, 0.10)',
          },
        },
        mab: {
          bg: '#0B0B0C',
          sidebar: '#111112',
          surface: '#161618',
          hover: '#1E1E20',
          elevated: '#1C1C1F',
          active: '#242427',
          border: 'rgba(255, 255, 255, 0.065)',
          'border-input': 'rgba(255, 255, 255, 0.10)',
          'border-hover': 'rgba(255, 255, 255, 0.22)',

          focus: '#8AB4F8',
          break: '#10B981',
          success: '#10B981',
          overtime: '#F59E0B',
          warning: '#F59E0B',
          draft: '#F59E0B',
          edited: '#A1A1AA',
          danger: '#F43F5E',

          text: {
            primary: '#E4E4E7',
            secondary: '#A1A1AA',
            muted: '#63636B',
          },

          tint: {
            'focus-12': 'rgba(138, 180, 248, 0.10)',
            'focus-24': 'rgba(138, 180, 248, 0.16)',
            'break-12': 'rgba(16, 185, 129, 0.10)',
            'warning-10': 'rgba(245, 158, 11, 0.08)',
            'warning-14': 'rgba(245, 158, 11, 0.12)',
            'edited-12': 'rgba(255, 255, 255, 0.05)',
            'edited-16': 'rgba(255, 255, 255, 0.08)',
            'danger-10': 'rgba(244, 63, 94, 0.08)',
            'danger-16': 'rgba(244, 63, 94, 0.14)',
          },
        },
      },
      fontFamily: {
        sans: ['Vazirmatn', 'system-ui', '-apple-system', 'Segoe UI', 'Tahoma', 'sans-serif'],
        mono: ['JetBrains Mono', 'ui-monospace', 'SFMono-Regular', 'Consolas', 'monospace'],
      },
      borderRadius: {
        'mab-badge-sm': '4px',
        'mab-badge': '6px',
        'mab-input': '10px',
        'mab-icon': '6px',
        'mab-stat': '10px',
        'mab-card': '10px',
        'mab-sheet': '12px',
        'mab-modal': '14px',
      },
      spacing: {
        'mab-titlebar': '36px',
        'mab-header': '36px',
        'mab-rail': '56px',
        'mab-rail-extended': '248px',
      },
      boxShadow: {
        'mab-card': 'none',
        'mab-dropdown': '0 10px 30px -4px rgba(0, 0, 0, 0.65)',
        'mab-modal': '0 20px 50px -10px rgba(0, 0, 0, 0.78)',
        'mab-glow-focus': 'none',
      },
    },
  },
  plugins: [],
};
