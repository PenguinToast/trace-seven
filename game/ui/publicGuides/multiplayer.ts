import { messages } from '../i18n/messages.ts'

export const multiplayer = {
  title: 'Play Netrunner online with friends',
  intro: 'For a private match, you and your friend each need a Trace Seven account.',
  tips: [
    ['Host a room', 'Select “Create room” and choose your side and format. Under “Seats & spectators”, choose “Invite only” for players and “No one” for spectators.'],
    ['Invite your friend', 'Create the room, then select “Copy invite”. Your friend opens the link you send and takes the open seat.'],
    ['Start the match', 'Choose decks if needed. One player selects “Ready”, then the other selects “Ready & start match”.'],
  ],
} as const

const [host, invite, start] = multiplayer.tips

export const multiplayerLabels = messages({
  [multiplayer.title]: [
    'Juga a Netrunner en línia amb amics', 'Netrunner online mit Freunden spielen', 'Juega a Netrunner en línea con amigos',
    'Jouez à Netrunner en ligne entre amis', 'Gioca a Netrunner online con gli amici', 'Netrunner で友達とオンライン対戦',
    '친구와 온라인으로 Netrunner 플레이하기', 'Zagraj w Netrunnera online ze znajomymi', 'Jogue Netrunner online com amigos',
    'Играйте в Netrunner онлайн с друзьями', '与好友在线玩 Netrunner', '與好友線上玩 Netrunner',
  ],
  [multiplayer.intro]: [
    'Per jugar una partida privada amb un amic, cadascú necessita el seu propi compte de Trace Seven.',
    'Für eine private Partie braucht ihr beide ein eigenes Trace Seven-Konto.',
    'Para jugar una partida privada con un amigo, cada uno necesita su propia cuenta de Trace Seven.',
    'Pour une partie privée, votre ami et vous devez chacun avoir un compte Trace Seven.',
    'Per una partita privata, tu e il tuo amico dovete avere ciascuno un account Trace Seven.',
    '友達と二人だけで対戦するには、それぞれに Trace Seven のアカウントが必要です。',
    '친구와 비공개로 대전하려면 두 사람 모두 각자의 Trace Seven 계정이 필요해요.',
    'Do prywatnej rozgrywki ze znajomym każde z was potrzebuje własnego konta Trace Seven.',
    'Para jogar uma partida privada com um amigo, cada um precisa da sua própria conta do Trace Seven.',
    'Для закрытой партии вам и вашему другу понадобятся отдельные учётные записи Trace Seven.',
    '要和好友进行私人对局，双方都需要有自己的 Trace Seven 账号。',
    '要和好友進行私人對局，雙方都需要有自己的 Trace Seven 帳號。',
  ],
  [host[0]]: [
    'Obre una sala', 'Raum einrichten', 'Abre una sala', 'Ouvrez un salon', 'Apri una stanza', 'ルームを作る',
    '방 열기', 'Załóż pokój', 'Abra uma sala', 'Создайте комнату', '创建房间', '建立房間',
  ],
  [host[1]]: [
    'Prem «Crea una sala» i tria el bàndol i el format. A «Places i espectadors», tria «Amb invitació» per als jugadors i «Ningú» per als espectadors.',
    'Wähle „Raum erstellen“, dann deine Seite und das Format. Wähle unter „Plätze und Zuschauer“ für Spieler „Nur auf Einladung“ und für Zuschauer „Niemand“.',
    'Pulsa «Crear sala» y elige tu bando y el formato. En «Plazas y espectadores», elige «Con invitación» para los jugadores y «Nadie» para los espectadores.',
    'Sélectionnez « Créer un salon » et choisissez votre camp et le format. Dans « Places et spectateurs », choisissez « Sur invitation » pour les joueurs et « Personne » pour les spectateurs.',
    'Seleziona «Crea stanza» e scegli il tuo lato e il formato. In «Posti e spettatori», scegli «Su invito» per i giocatori e «Nessuno» per gli spettatori.',
    '「ルーム作成」で陣営とフォーマットを選びます。「参加・観戦」で参加を「招待のみ」、観戦を「誰も不可」に設定します。',
    '‘방 만들기’에서 진영과 형식을 고르세요. ‘참가 및 관전’에서 참가는 ‘초대 전용’, 관전은 ‘없음’으로 설정하세요.',
    'Wybierz „Utwórz pokój”, a następnie stronę i format. W sekcji „Miejsca i widzowie” wybierz „Na zaproszenie” dla graczy i „Nikt” dla widzów.',
    'Selecione “Criar sala” e escolha seu lado e o formato. Em “Vagas e espectadores”, escolha “Só por convite” para os jogadores e “Ninguém” para os espectadores.',
    'Нажмите «Создать комнату», выберите сторону и формат. В разделе «Игроки и зрители» выберите «По приглашению» для игроков и «Никто» для зрителей.',
    '点击“创建房间”，选择阵营和赛制。在“参赛与观战”中，将参赛权限设为“仅限邀请”，观战权限设为“无人”。',
    '點選「建立房間」，選擇陣營和賽制。在「參賽與觀戰」中，將參賽權限設為「僅限邀請」，觀戰權限設為「無人」。',
  ],
  [invite[0]]: [
    'Convida un amic', 'Freund einladen', 'Invita a un amigo', 'Invitez un ami', 'Invita un amico', '友達を招待する',
    '친구 초대하기', 'Zaproś znajomego', 'Convide um amigo', 'Пригласите друга', '邀请好友', '邀請好友',
  ],
  [invite[1]]: [
    'Crea la sala i prem «Copia la invitació». Envia l’enllaç al teu amic perquè pugui ocupar la plaça lliure.',
    'Erstelle den Raum und wähle „Einladung kopieren“. Schicke deinem Freund den Link, damit er den freien Platz einnehmen kann.',
    'Crea la sala y pulsa «Copiar invitación». Envía el enlace a tu amigo para que ocupe la plaza libre.',
    'Créez le salon, puis sélectionnez « Copier l’invitation ». Envoyez le lien à votre ami pour qu’il puisse prendre la place libre.',
    'Crea la stanza, poi seleziona «Copia invito». Invia il link al tuo amico perché possa occupare il posto libero.',
    'ルームを作成したら「招待をコピー」を選び、リンクを友達に送ります。友達はリンクを開き、空いている陣営で参加します。',
    '방을 만든 뒤 ‘초대 복사’를 선택하세요. 친구에게 링크를 보내면 친구가 링크를 열어 빈자리에 참가할 수 있어요.',
    'Po utworzeniu pokoju wybierz „Kopiuj zaproszenie”. Wyślij link znajomemu, by mógł zająć wolne miejsce.',
    'Crie a sala e selecione “Copiar convite”. Envie o link ao seu amigo para que ele ocupe a vaga.',
    'Создайте комнату и нажмите «Копировать приглашение». Отправьте другу ссылку, чтобы он мог занять свободное место.',
    '创建房间后，点击“复制邀请”，将链接发给好友。好友打开链接即可选择空位加入。',
    '建立房間後，點選「複製邀請」，將連結傳給好友。好友開啟連結即可選擇空位加入。',
  ],
  [start[0]]: [
    'Comença la partida', 'Partie starten', 'Empieza la partida', 'Lancez la partie', 'Inizia la partita', '対戦を始める',
    '대전 시작하기', 'Rozpocznij grę', 'Comece a partida', 'Начните игру', '开始对局', '開始對局',
  ],
  [start[1]]: [
    'Trieu les baralles si cal. Un jugador prem «A punt» i l’altre, «Confirma i comença la partida».',
    'Wählt bei Bedarf eure Decks aus. Einer wählt „Bereit“, der andere anschließend „Bereit und Partie starten“.',
    'Elijan los mazos si hace falta. Un jugador pulsa «Listo» y el otro, «Confirmar e iniciar partida».',
    'Choisissez vos decks si nécessaire. L’un sélectionne « Prêt », puis l’autre « Confirmer et lancer la partie ».',
    'Scegliete i mazzi se necessario. Un giocatore seleziona «Pronto», poi l’altro seleziona «Conferma e inizia la partita».',
    '必要に応じてデッキを選びます。一人が「準備完了」を選び、もう一人が「準備完了・対戦開始」を選びます。',
    '필요하면 각자 덱을 고르세요. 한 사람이 ‘준비 완료’를 누른 뒤 다른 사람이 ‘준비 완료 및 게임 시작’을 누르세요.',
    'W razie potrzeby wybierzcie talie. Jeden gracz wybiera „Gotowe”, a drugi „Potwierdź i rozpocznij grę”.',
    'Se necessário, escolham os baralhos. Um jogador seleciona “Pronto” e o outro, “Confirmar e iniciar partida”.',
    'При необходимости выберите колоды. Один игрок нажимает «Готов», затем второй — «Подтвердить и начать игру».',
    '如有需要，双方各自选择牌组。一方点击“已准备”，另一方再点击“准备并开始对局”。',
    '如有需要，雙方各自選擇牌組。一方點選「已準備」，另一方再點選「準備並開始對局」。',
  ],
})
