import { messages } from './messages.ts'

export const subroutineChoices = messages({
  'Skip for this break': [
    'Omet en trencar aquestes subrutines', 'Für diesen Ausschaltvorgang auslassen',
    'Omitir al romper estas subrutinas', 'Ignorer pour cette neutralisation',
    'Salta per queste subroutine', '今回のブレイク中は使わない',
    '이번 깨기 중에는 사용 안 함', 'Pomiń przy łamaniu tych poleceń',
    'Ignorar ao quebrar estas sub-rotinas', 'Пропустить при сломе этих подпрограмм',
    '本次破解期间跳过', '本次破解期間略過',
  ],
  'Skip this time': [
    'Omet aquest cop', 'Diesmal auslassen', 'Omitir esta vez', 'Ignorer cette fois', 'Salta questa volta',
    '今回は使わない', '이번에는 사용 안 함', 'Tym razem pomiń', 'Ignorar desta vez',
    'Пропустить в этот раз', '这次跳过', '這次略過',
  ],
  'Choose one subroutine to leave unchanged': [
    'Tria una subrutina que quedarà igual', 'Wähle eine Subroutine, die unverändert bleibt',
    'Elige una subrutina que quede sin cambios', 'Choisissez une routine à laisser telle quelle',
    'Scegli una subroutine da lasciare invariata', '状態を変えないサブルーチンを1つ選ぶ',
    '그대로 둘 서브루틴 1개를 선택하세요', 'Wybierz jedno polecenie, które pozostanie bez zmian',
    'Escolha uma sub-rotina para manter como está', 'Выберите одну подпрограмму, которая останется без изменений',
    '选择一个保持原状的子进程', '選擇一個保持原狀的子進程',
  ],
  'Leave unchanged': [
    'Deixa igual', 'Unverändert lassen', 'Dejar igual', 'Laisser tel quel', 'Lascia invariato', 'そのままにする',
    '그대로 두기', 'Bez zmian', 'Manter como está', 'Оставить как есть', '保持原状', '保持原狀',
  ],
  'Prevent a break': [
    'Evita que es trenqui una subrutina', 'Ausschalten verhindern', 'Evitar que se rompa una subrutina', 'Empêcher une neutralisation',
    'Impedisci di infrangere una subroutine', 'ブレイクを1つ防ぐ', '서브루틴 깨기 방지', 'Zapobiegnij złamaniu polecenia',
    'Impedir a quebra de uma sub-rotina', 'Предотвратить взлом', '防止破解一个子进程', '防止破解一個子進程',
  ],
  'Allow the break': [
    'Permet que es trenqui', 'Ausschalten zulassen', 'Permitir que se rompa', 'Autoriser la neutralisation', 'Lascia infrangere la subroutine',
    'ブレイクを許可', '깨기 허용', 'Pozwól na złamanie', 'Permitir a quebra', 'Разрешить взлом', '允许破解', '允許破解',
  ],
})
