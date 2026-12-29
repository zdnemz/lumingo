//! Every sentence the app itself says, in both interface languages side by side.
//! A missing translation does not compile. Lesson content comes from the unit
//! files.

use app_core::CoreError;
use app_core::api::{
    EngineFaultView, ErrorCode, EstimateLevel, EstimateStatus, ProbeFailureKind, SessionKind,
    SkillEstimateView, UiLanguage,
};
use chrono::{DateTime, Datelike, Local};
use curriculum::Localized;

macro_rules! copy {
    ($($name:ident: $en:literal, $id:literal;)*) => {
        pub struct Copy {
            pub language: UiLanguage,
            $(pub $name: &'static str,)*
        }
        const EN: Copy = Copy { language: UiLanguage::En, $($name: $en,)* };
        const ID: Copy = Copy { language: UiLanguage::Id, $($name: $id,)* };
    };
}

copy! {
    starting: "Getting your lesson ready", "Menyiapkan pelajaran";
    start_failed: "Lumingo could not open your lessons", "Lumingo tidak bisa membuka pelajaranmu";
    start_failed_hint: "Try again, or close Lumingo and open it again. If this stays, send this message when you ask for help:", "Coba lagi, atau tutup Lumingo lalu buka lagi. Kalau tetap begini, kirim pesan ini saat meminta bantuan:";
    try_again: "Try again", "Coba lagi";
    start_lesson: "Start lesson", "Mulai belajar";
    continue_lesson: "Practise again", "Latihan lagi";
    all_done: "You have finished every lesson", "Semua pelajaran sudah selesai";
    all_done_hint: "Go back to any time you like. Practice keeps Lumi bright.", "Kamu boleh mengulang kapan saja. Latihan menjaga Lumi tetap terang.";
    no_lessons: "No lessons found", "Pelajaran tidak ditemukan";
    no_lessons_hint: "The lesson files are missing from this copy of Lumingo. Download it again to get them back.", "Berkas pelajaran tidak ada di salinan Lumingo ini. Unduh ulang untuk mendapatkannya.";
    light_none: "This is Lumi. Every answer you give makes the lantern brighter.", "Ini Lumi. Setiap jawabanmu membuat lenteranya lebih terang.";
    light_some: "Lumi is brighter because you practised.", "Lumi lebih terang karena kamu berlatih.";
    leave: "Leave lesson", "Keluar dari pelajaran";
    leave_question: "Leave this lesson?", "Keluar dari pelajaran ini?";
    leave_hint: "Your answers are saved, but the lesson starts again from the beginning.", "Jawabanmu tersimpan, tetapi pelajaran mulai lagi dari awal.";
    stay: "Keep going", "Lanjut belajar";
    check: "Check", "Periksa";
    checking: "Checking", "Memeriksa";
    next: "Continue", "Lanjut";
    correct: "Correct", "Benar";
    almost: "Almost", "Hampir benar";
    wrong: "Not quite", "Belum tepat";
    saved: "Saved", "Tersimpan";
    saved_hint: "This answer needs an AI provider to be scored. It is kept for later.", "Jawaban ini perlu penyedia AI untuk dinilai. Jawabannya disimpan dulu.";
    answer_was: "Answer:", "Jawaban:";
    your_answer: "Your answer", "Jawabanmu";
    word_bank: "Words to use", "Kata yang tersedia";
    reading: "The AI is reading what you wrote.", "AI sedang membaca tulisanmu.";
    finished: "Lesson finished", "Pelajaran selesai";
    finished_passed: "You passed this unit.", "Kamu lulus unit ini.";
    finished_open: "Good work. The unit stays open until its last tasks are done.", "Kerja bagus. Unit ini tetap terbuka sampai tugas terakhirnya selesai.";
    back_home: "Back to home", "Kembali ke beranda";
    nav_home: "Home", "Beranda";
    nav_lessons: "Lessons", "Pelajaran";
    nav_practice: "Practice", "Latihan";
    nav_progress: "Progress", "Kemajuan";
    nav_settings: "Settings", "Pengaturan";
    back: "Back", "Kembali";
    cancel: "Cancel", "Batal";
    finish: "Finish", "Selesai";
    loading: "One moment", "Sebentar";
    leave_confirm: "Leave", "Keluar";

    lesson_goals: "What this lesson is for", "Tujuan pelajaran ini";
    or_practise: "Or practise freely", "Atau latihan bebas";
    level: "Level", "Tingkat";
    unit_done: "Passed", "Lulus";
    unit_skipped: "Skipped", "Dilewati";
    unit_begun: "In progress", "Sedang dipelajari";
    unit_next: "Next", "Berikutnya";

    explanation: "How it works", "Penjelasan";
    tip: "Tip", "Tips";
    culture_note: "Good to know", "Perlu diketahui";
    new_words: "New words", "Kata baru";
    to_exercises: "Go to the exercises", "Langsung ke soal";
    your_role: "You are", "Peranmu";
    goals: "Try to do this", "Coba lakukan ini";
    start_talk: "Start the conversation", "Mulai percakapan";
    end_talk: "End the conversation", "Akhiri percakapan";
    talk_over: "Conversation finished", "Percakapan selesai";
    talk_over_hint: "This conversation is practice. It is not scored.", "Percakapan ini latihan, jadi tidak dinilai.";

    tutor: "Lumi", "Lumi";
    you: "You", "Kamu";
    typing: "Lumi is writing", "Lumi sedang menulis";
    message: "Your message", "Pesanmu";
    message_hint: "Enter sends, Shift+Enter starts a new line.", "Enter untuk mengirim, Shift+Enter untuk baris baru.";
    chat_empty: "Write something to begin.", "Tulis sesuatu untuk memulai.";
    voice_empty: "Say hello to Lumi to begin.", "Sapa Lumi untuk memulai.";
    send: "Send", "Kirim";
    chat_full: "That was the last message of this conversation.", "Itu pesan terakhir di percakapan ini.";
    ai_gone: "The AI could not be reached. What you wrote is kept. Check your internet connection, then try again.", "AI tidak bisa dihubungi. Tulisanmu tetap tersimpan. Periksa sambungan internetmu, lalu coba lagi.";

    practice_note: "Free practice makes Lumi brighter. It never counts toward your level estimates.", "Latihan bebas membuat Lumi lebih terang, tetapi tidak ikut dihitung dalam perkiraan tingkatmu.";
    talk_name: "Chat with Lumi", "Ngobrol dengan Lumi";
    talk_about: "About anything you like, at your level.", "Tentang apa saja, sesuai tingkatmu.";
    write_name: "Write", "Menulis";
    write_about: "Write a short text and see what to fix.", "Tulis teks pendek, lalu lihat apa yang perlu diperbaiki.";
    read_name: "Read", "Membaca";
    read_about: "Read a text at your level and answer a few questions.", "Baca teks yang sesuai tingkatmu, lalu jawab beberapa pertanyaan.";
    talk_topic: "What do you want to talk about?", "Mau ngobrol tentang apa?";
    write_topic: "What do you want to write about?", "Mau menulis tentang apa?";
    read_topic: "What do you want to read about?", "Mau membaca tentang apa?";
    suggestions: "Or pick one of these", "Atau pilih salah satu";
    level_question: "How hard should it be?", "Seberapa sulit?";
    level_hint: "A1 is the easiest and C2 the hardest.", "A1 paling mudah, C2 paling sulit.";
    mode_question: "When you make a mistake", "Kalau kamu salah";
    mode_fluency: "Let me keep going", "Biarkan aku lanjut";
    mode_accuracy: "Correct me right away", "Langsung perbaiki";
    begin: "Start", "Mulai";
    no_ai_talk: "Lumi needs an AI to chat with you, and none is connected yet.", "Lumi perlu AI untuk ngobrol denganmu, dan belum ada yang tersambung.";
    no_ai_write: "No AI is connected yet. You can write and save a text, but only an AI can show you what to fix.", "Belum ada AI yang tersambung. Kamu tetap bisa menulis dan menyimpannya, tetapi hanya AI yang bisa menunjukkan apa yang perlu diperbaiki.";
    no_ai_read: "No AI is connected yet, so you will read a text from your lessons.", "Belum ada AI yang tersambung, jadi kamu akan membaca teks dari pelajaranmu.";
    connect_ai: "Connect an AI", "Sambungkan AI";
    practice_over: "Practice finished", "Latihan selesai";
    back_practice: "Back to practice", "Kembali ke latihan";

    draft: "Your text", "Tulisanmu";
    draft_leave: "Finish without checking this text? It will not be saved.", "Selesai tanpa memeriksa teks ini? Teksnya tidak akan disimpan.";
    draft_stay: "Keep writing", "Lanjut menulis";
    check_draft: "Check my text", "Periksa tulisanku";
    draft_reading: "The AI is reading your text. This can take a minute.", "AI sedang membaca tulisanmu. Bisa sampai semenit.";
    draft_kept: "Your text is saved. It could not be checked, because no AI can be reached now.", "Tulisanmu tersimpan. Teks ini belum bisa diperiksa karena belum ada AI yang bisa dihubungi.";
    parts_wait: "The AI could not say how each part went this time.", "Kali ini AI belum bisa menilai tiap bagiannya.";
    draft_failed: "Your text is saved, but the AI could not check it. Try again in a moment.", "Tulisanmu tersimpan, tetapi AI belum bisa memeriksanya. Coba lagi sebentar lagi.";
    to_fix: "What to fix", "Yang perlu diperbaiki";
    nothing_to_fix: "No mistakes found in this text.", "Tidak ada kesalahan yang ditemukan di teks ini.";
    better: "Better:", "Lebih baik:";
    revise: "Fix your text, then check it again to see what changed.", "Perbaiki teksmu, lalu periksa lagi untuk melihat perubahannya.";
    parts: "How each part went", "Nilai tiap bagian";
    band_review: "Not sure yet", "Belum pasti";
    off_task: "This text does not answer the topic yet.", "Teks ini belum menjawab topiknya.";

    making_text: "The AI is writing a text for you. This can take a minute.", "AI sedang menulis teks untukmu. Bisa sampai semenit.";
    glossary: "Words that may be new", "Kata yang mungkin baru";
    questions: "Questions", "Pertanyaan";
    another_text: "Another text", "Teks lain";
    text_unreachable: "The AI could not be reached, so this text comes from your lessons.", "AI tidak bisa dihubungi, jadi teks ini diambil dari pelajaranmu.";
    text_unusable: "The AI's texts did not pass our checks, so this one comes from your lessons.", "Teks dari AI tidak lolos pemeriksaan, jadi teks ini diambil dari pelajaranmu.";
    no_text: "No text for this level yet", "Belum ada teks untuk tingkat ini";
    no_text_hint: "Pick another level, or connect an AI that can write one for you.", "Pilih tingkat lain, atau sambungkan AI yang bisa menuliskannya untukmu.";

    progress_limits: "Nobody checks these estimates by hand. They only describe your results on scored tasks in this app. Free practice does not count.", "Perkiraan ini tidak diperiksa oleh orang. Isinya hanya menggambarkan hasilmu pada tugas yang dinilai di aplikasi ini. Latihan bebas tidak dihitung.";
    listening: "Listening", "Menyimak";
    speaking: "Speaking", "Berbicara";
    reading_skill: "Reading", "Membaca";
    writing_skill: "Writing", "Menulis";
    not_enough: "Not enough evidence yet", "Belum cukup bukti";
    overview: "Overview", "Ringkasan";
    work_title: "The answers behind this", "Jawaban di baliknya";
    no_work: "No scored answers yet.", "Belum ada jawaban yang dinilai.";
    answer_given: "You answered:", "Jawabanmu:";
    quoted: "Quote:", "Kutipan:";
    scorer_said: "Reason:", "Alasan:";
    errors_title: "Mistakes that come back", "Kesalahan yang berulang";
    errors_empty: "Mistakes the AI finds in your writing and chats show up here.", "Kesalahan yang ditemukan AI di tulisan dan obrolanmu akan muncul di sini.";
    lessons_title: "Lessons passed", "Pelajaran yang lulus";
    recent_title: "Recent practice", "Latihan terakhir";
    recent_empty: "Nothing yet. Your first lesson will show up here.", "Belum ada. Pelajaran pertamamu akan muncul di sini.";
    stopped_early: "stopped early", "berhenti lebih awal";
    kind_lesson: "Lesson", "Pelajaran";
    kind_conversation: "Conversation", "Percakapan";
    kind_chat: "Chat", "Obrolan";
    kind_writing: "Writing", "Menulis";
    kind_reading: "Reading", "Membaca";
    kind_drill: "Drill", "Latihan singkat";
    kind_review: "Review", "Ulasan";
    kind_checkpoint: "Checkpoint", "Tes unit";
    kind_placement: "Placement test", "Tes penempatan";

    display: "Display", "Tampilan";
    language_label: "Language", "Bahasa";
    theme: "Colours", "Warna";
    theme_system: "Same as the computer", "Ikut komputer";
    theme_light: "Light", "Terang";
    theme_dark: "Dark", "Gelap";
    text_size: "Text size", "Ukuran teks";
    text_normal: "Normal", "Biasa";
    text_large: "Large", "Besar";
    text_largest: "Largest", "Terbesar";
    learning: "Learning", "Belajar";
    l1_help: "Indonesian translations in lessons", "Terjemahan Indonesia di pelajaran";
    l1_help_hint: "Automatic shows them for A1 and A2.", "Otomatis menampilkannya untuk A1 dan A2.";
    automatic: "Automatic", "Otomatis";
    on: "On", "Nyala";
    off: "Off", "Mati";
    ai: "AI", "AI";
    ai_none: "No AI is connected. Lessons work without it. You need one to chat, and to get your writing checked.", "Belum ada AI yang tersambung. Pelajaran tetap bisa dipakai tanpa AI. Kamu perlu AI untuk ngobrol dan supaya tulisanmu diperiksa.";
    ai_in_use: "In use", "Dipakai";
    ai_use: "Use this", "Pakai ini";
    ai_test: "Test", "Uji";
    ai_testing: "Testing", "Menguji";
    ai_works: "The connection works.", "Sambungannya berfungsi.";
    ai_remove: "Disconnect", "Putuskan";
    ai_remove_sure: "Disconnect this AI? Its key is deleted from this computer.", "Putuskan AI ini? Kuncinya dihapus dari komputer ini.";
    ai_remove_yes: "Yes, disconnect", "Ya, putuskan";
    ai_other: "Connect another AI", "Sambungkan AI lain";
    ai_env: "This one comes from the .env file on this computer. Change it there.", "Yang ini berasal dari berkas .env di komputer ini. Ubah di berkas itu.";
    ai_file_broken: "The file with your AI connections has a problem:", "Berkas sambungan AI-mu bermasalah:";
    data: "Your data", "Datamu";
    data_where: "Lumingo keeps everything you do in a folder on this computer. What you practise with an AI is also sent to that service.", "Lumingo menyimpan semua yang kamu kerjakan di sebuah folder di komputer ini. Latihan yang memakai AI juga dikirim ke layanan AI itu.";
    open_folder: "Open the folder", "Buka foldernya";
    export: "Save a copy", "Simpan salinan";
    export_hint: "One JSON file with everything Lumingo keeps about you. It never holds your AI key.", "Satu berkas JSON berisi semua yang disimpan Lumingo tentangmu. Kunci AI tidak pernah ada di dalamnya.";
    export_busy: "Preparing the file", "Menyiapkan berkas";
    delete: "Delete everything", "Hapus semuanya";
    delete_hint: "Deletes your answers, texts, scores, progress and Lumi's light. This cannot be undone. Your AI connection stays.", "Menghapus jawaban, tulisan, nilai, kemajuan, dan cahaya Lumi. Ini tidak bisa dibatalkan. Sambungan AI-mu tetap ada.";
    delete_question: "Delete everything you did in Lumingo?", "Hapus semua yang kamu kerjakan di Lumingo?";
    delete_yes: "Yes, delete it", "Ya, hapus";
    delete_busy: "Deleting", "Menghapus";
    deleted: "Everything is deleted.", "Semuanya sudah dihapus.";
    about: "About", "Tentang";
    about_text: "Lumingo is free and open source. The code is under the Apache 2.0 licence, and the lessons are under CC BY-SA 4.0.", "Lumingo gratis dan sumbernya terbuka. Kodenya berlisensi Apache 2.0, dan pelajarannya berlisensi CC BY-SA 4.0.";
    about_font: "The font is Atkinson Hyperlegible Next by the Braille Institute, under the SIL Open Font License 1.1.", "Hurufnya Atkinson Hyperlegible Next buatan Braille Institute, berlisensi SIL Open Font License 1.1.";

    connect_title: "Connect an AI", "Sambungkan AI";
    connect_why: "Lumi uses an AI service to chat with you and to check your writing. You bring your own key. Google has a free plan that works well here.", "Lumi memakai layanan AI untuk ngobrol denganmu dan memeriksa tulisanmu. Kuncinya kamu bawa sendiri. Google punya paket gratis yang cocok untuk ini.";
    connect_step1: "Open Google AI Studio and sign in with your Google account.", "Buka Google AI Studio dan masuk dengan akun Google-mu.";
    connect_step2: "Choose Get API key, then Create API key, and copy the key.", "Pilih Get API key, lalu Create API key, dan salin kuncinya.";
    connect_step3: "Paste the key here.", "Tempel kuncinya di sini.";
    connect_open: "Open Google AI Studio", "Buka Google AI Studio";
    key: "API key", "Kunci API";
    key_hint: "A key works like a password. Lumingo keeps it as plain text in a file on this computer and sends it only to the service you choose.", "Kunci ini seperti kata sandi. Lumingo menyimpannya sebagai teks biasa di sebuah berkas di komputer ini dan hanya mengirimnya ke layanan yang kamu pilih.";
    show_key: "Show the key", "Lihat kuncinya";
    hide_key: "Hide the key", "Sembunyikan kuncinya";
    connect: "Connect", "Sambungkan";
    connecting: "Trying the connection", "Mencoba sambungan";
    connected: "Connected. You can chat with Lumi now.", "Tersambung. Sekarang kamu bisa ngobrol dengan Lumi.";
    advanced: "Use another service", "Pakai layanan lain";
    simple: "Use Google AI Studio", "Pakai Google AI Studio";
    protocol: "Type of service", "Jenis layanan";
    protocol_openai: "OpenAI compatible", "Kompatibel OpenAI";
    protocol_anthropic: "Anthropic", "Anthropic";
    base_url: "Address", "Alamat";
    model: "Model", "Model";
    model_hint: "Model names change now and then. If the test does not know this one, look up the newest name at the service.", "Nama model kadang berubah. Kalau pengujian tidak mengenalinya, cari nama terbarunya di layanan itu.";
    sent_title: "What leaves this computer", "Yang keluar dari komputer ini";
    sent_text: "What you type in lessons, chats and drafts goes to the service you choose, together with the lesson it belongs to. How you use the app does not.", "Yang kamu ketik di pelajaran, obrolan, dan draf dikirim ke layanan yang kamu pilih, bersama pelajaran yang terkait. Cara kamu memakai aplikasi ini tidak ikut dikirim.";
    sent_free: "On the free plan, Google says it may use your texts and the replies to improve its products, and that people may read them. This was written on 6 October 2026, so read the current terms first.", "Di paket gratis, Google menyatakan boleh memakai teksmu dan jawabannya untuk meningkatkan produknya, dan orang bisa membacanya. Ini ditulis pada 6 Oktober 2026, jadi baca dulu ketentuan yang terbaru.";
    sent_advice: "Do not write passwords, ID numbers or other private details in your practice.", "Jangan menulis kata sandi, nomor identitas, atau data pribadi lain saat berlatih.";

    fail_auth: "The service did not accept the key. Copy the whole key again and paste it here.", "Layanan tidak menerima kuncinya. Salin lagi seluruh kuncinya, lalu tempel di sini.";
    fail_network: "The service could not be reached. Check your internet connection and the address.", "Layanan tidak bisa dihubungi. Periksa sambungan internet dan alamatnya.";
    fail_timeout: "The service took too long to answer. Try again in a moment.", "Layanan terlalu lama menjawab. Coba lagi sebentar lagi.";
    fail_rate: "The service is limiting requests. Wait a minute, then try again.", "Layanan sedang membatasi permintaan. Tunggu semenit, lalu coba lagi.";
    fail_provider: "The service reported a problem on its side. Try again in a moment.", "Layanan melaporkan masalah di pihaknya. Coba lagi sebentar lagi.";
    fail_reply: "The service answered in a way Lumingo does not understand. Check the type of service and the model name.", "Layanan menjawab dengan cara yang tidak dipahami Lumingo. Periksa jenis layanan dan nama modelnya.";
    fail_setup: "These details cannot be used. The address must start with https://, unless it is on this computer.", "Isian ini tidak bisa dipakai. Alamat harus diawali https://, kecuali kalau layanannya di komputer ini.";
    fail_cancelled: "The test was stopped. Try again when you are ready.", "Pengujian dihentikan. Coba lagi kalau sudah siap.";

    play: "Listen", "Dengarkan";
    play_soon: "Getting the sound ready", "Menyiapkan suara";
    play_stop: "Stop", "Berhenti";
    sound_failed: "The sound could not be played. Check your speakers, then try again.", "Suara tidak bisa diputar. Periksa pengeras suaramu, lalu coba lagi.";
    heard: "What was said", "Yang diucapkan";
    said: "I said it", "Sudah kuucapkan";
    said_hint: "This one is for you alone. Lumingo does not listen here.", "Bagian ini untuk dirimu sendiri. Lumingo tidak mendengarkan di sini.";

    voice: "Voice", "Suara";
    voice_why: "To listen to you and to speak, Lumi needs the models below. They stay on this computer, and so does your voice. When you talk with Lumi, only the text of what you say goes to your AI service.", "Supaya bisa mendengarkanmu dan berbicara, Lumi perlu model di bawah ini. Modelnya disimpan di komputer ini, dan suaramu tidak keluar dari sini. Saat kamu berbicara dengan Lumi, hanya teks ucapanmu yang dikirim ke layanan AI-mu.";
    voice_not_built: "This version of Lumingo has no sound yet. You can do everything else.", "Versi Lumingo ini belum punya suara. Bagian lainnya tetap bisa dipakai.";
    voice_not_out: "The voice models are not out yet. They will come in a later version of Lumingo. You can do everything else.", "Model suaranya belum tersedia. Nanti hadir di versi Lumingo berikutnya. Bagian lainnya tetap bisa dipakai.";
    part_vad: "Notices when you speak", "Mengenali saat kamu bicara";
    part_stt: "Writes down what you say", "Menuliskan ucapanmu";
    part_tts: "Lumi's voice, made by the computer", "Suara Lumi, buatan komputer";
    read_licence: "Read the licence", "Baca lisensinya";
    licence_limits: "This licence has limits on use. In short: do not use the voice to break the law, deceive people, pose as someone else or do harm, and say that a computer made it when you share it. The text below is what counts.", "Lisensi ini punya batasan pemakaian. Intinya: jangan memakai suaranya untuk melanggar hukum, menipu, menyamar sebagai orang lain, atau merugikan orang, dan sebutkan bahwa suaranya buatan komputer kalau kamu membagikannya. Yang berlaku adalah teks di bawah ini.";
    fetch_agree: "By downloading you agree to the licences above.", "Dengan mengunduh, kamu menyetujui lisensi di atas.";
    fetch_on: "Go on with the download", "Lanjutkan unduhan";
    fetch_paused: "The download is paused. What is already here is kept.", "Unduhan dijeda. Yang sudah terunduh tetap disimpan.";
    fetch_pause: "Pause", "Jeda";
    fetch_stay: "You can go on learning meanwhile.", "Kamu bisa lanjut belajar sambil menunggu.";
    fetch_failed: "The download stopped. Check your internet connection and the space on your disk, then try again. What is already here is kept.", "Unduhan berhenti. Periksa sambungan internet dan sisa ruang disk, lalu coba lagi. Yang sudah terunduh tetap disimpan.";
    voice_ready: "Lumi can listen and speak now. The voice is made by the computer.", "Sekarang Lumi bisa mendengarkan dan berbicara. Suaranya buatan komputer.";
    microphone: "Microphone", "Mikrofon";
    speaker: "Speakers", "Pengeras suara";
    change: "Change", "Ganti";
    close: "Close", "Tutup";
    none_found: "None found. Connect one, then open this page again.", "Tidak ditemukan. Pasang dulu, lalu buka lagi halaman ini.";
    no_devices: "Lumingo could not see the microphones and speakers of this computer.", "Lumingo tidak bisa melihat mikrofon dan pengeras suara di komputer ini.";
    test: "Try it", "Coba";
    test_hint: "Say a few words for three seconds, and you hear them back.", "Ucapkan beberapa kata selama tiga detik, lalu kamu akan mendengarnya kembali.";
    test_now: "Say something now. You hear it back in a moment, and nothing is kept.", "Bicaralah sekarang. Sebentar lagi kamu mendengarnya kembali, dan rekamannya tidak disimpan.";
    test_good: "The microphone works.", "Mikrofonnya berfungsi.";
    test_silent: "Lumingo heard nothing. Check that the microphone is on and not muted, or choose another one.", "Lumingo tidak mendengar apa pun. Pastikan mikrofonnya menyala dan tidak dibisukan, atau pilih yang lain.";
    test_loud: "The sound is too loud and breaks up. Move back a little or turn the microphone down.", "Suaranya terlalu keras sampai pecah. Mundur sedikit atau kecilkan mikrofonnya.";
    test_failed: "The test did not work. Check that the microphone and speakers are connected and that Windows lets apps use the microphone.", "Percobaannya gagal. Pastikan mikrofon dan pengeras suara terpasang dan Windows mengizinkan aplikasi memakai mikrofon.";

    how_question: "How do you want to talk?", "Mau ngobrol dengan cara apa?";
    how_aloud: "Speak", "Bicara";
    how_typed: "Type", "Ketik";
    how_type_instead: "Type instead", "Ketik saja";
    voice_needed: "To talk aloud, Lumi's voice has to be set up on this computer first.", "Untuk ngobrol dengan suara, suara Lumi perlu disiapkan dulu di komputer ini.";
    voice_get: "Set up the voice", "Siapkan suara";
    voice_loading: "Lumi is getting ready to listen. The first time takes longest.", "Lumi sedang bersiap mendengarkan. Yang pertama paling lama.";
    voice_failed: "The microphone or the voice could not start. Try it out in Settings, under Voice.", "Mikrofon atau suaranya tidak bisa dimulai. Coba dulu di Pengaturan, bagian Suara.";
    voice_listening: "Your turn. Just speak.", "Giliranmu. Bicara saja.";
    voice_holding: "Take your time. Lumi waits.", "Santai saja. Lumi menunggu.";
    voice_transcribing: "Writing down what you said", "Menuliskan ucapanmu";
    voice_thinking: "Lumi is thinking", "Lumi sedang berpikir";
    voice_speaking: "Lumi is speaking", "Lumi sedang bicara";
    voice_paused: "Paused. The microphone is off.", "Dijeda. Mikrofonnya mati.";
    voice_hold: "I need more time", "Aku butuh waktu";
    voice_done: "Done, send it", "Sudah, kirim";
    voice_skip: "Skip", "Lewati";
    voice_resume: "Go on", "Lanjutkan";
    voice_pause: "Pause", "Jeda";
    voice_type: "Type", "Ketik";
    voice_speak: "Back to speaking", "Kembali bicara";
    voice_type_hint: "The microphone is still on.", "Mikrofonnya masih menyala.";
    fix: "Not what I said", "Bukan itu ucapanku";
    fix_hint: "Lumi's reply stays the same. The microphone is still on.", "Balasan Lumi tidak berubah. Mikrofon tetap menyala.";
    save: "Save", "Simpan";
    fault_microphone: "The microphone stopped working. Check that it is connected, then try again.", "Mikrofonnya berhenti bekerja. Pastikan terpasang, lalu coba lagi.";
    fault_hearing: "Lumi could not understand the sound. Try again.", "Lumi tidak bisa mengolah suaranya. Coba lagi.";
    fault_speaking: "Lumi's voice stopped working. Try again.", "Suara Lumi berhenti bekerja. Coba lagi.";
    fault_speaker: "The speakers stopped working. Check that they are connected, then try again.", "Pengeras suaranya berhenti bekerja. Pastikan terpasang, lalu coba lagi.";

    error_input: "Lumingo could not use that. Check what you filled in and try again.", "Lumingo tidak bisa memakai isian itu. Periksa lagi, lalu coba sekali lagi.";
    error_busy: "Lumingo is still busy with the last step. Wait a moment, then try again.", "Lumingo masih mengerjakan langkah sebelumnya. Tunggu sebentar, lalu coba lagi.";
    error_missing: "That item is no longer there.", "Item itu sudah tidak ada.";
    error_unavailable: "This part is not in this version yet.", "Bagian ini belum ada di versi ini.";
    error_no_ai: "No AI is connected yet.", "Belum ada AI yang tersambung.";
    error_storage: "Lumingo could not read or write its data. Check that the disk is not full.", "Lumingo tidak bisa membaca atau menulis datanya. Pastikan disk tidak penuh.";
    error_internal: "Something went wrong inside Lumingo. Try again.", "Ada yang salah di dalam Lumingo. Coba lagi.";
}

impl Copy {
    pub fn of(language: UiLanguage) -> &'static Self {
        match language {
            UiLanguage::En => &EN,
            UiLanguage::Id => &ID,
        }
    }

    /// Lesson text in the interface language, or English when it has no
    /// translation.
    pub fn pick(&self, text: &Localized) -> String {
        match (self.language, &text.id) {
            (UiLanguage::Id, Some(id)) => id.clone(),
            _ => text.en.clone(),
        }
    }

    /// Without the unit's length: it counts tasks this version leaves out.
    pub fn lesson_meta(&self, level: &str, sequence: u8) -> String {
        format!("{level}, unit {sequence}")
    }

    pub fn step(&self, current: u32, total: u32) -> String {
        match self.language {
            UiLanguage::En => format!("{current} of {total}"),
            UiLanguage::Id => format!("{current} dari {total}"),
        }
    }

    /// Why tasks were left out: conversations without an AI, listening without a
    /// voice (and whether this version can have one), and tasks that judge how the
    /// learner speaks.
    pub fn left_out(&self, talks: usize, mute: (usize, bool), judged: usize) -> Option<String> {
        let all = talks + mute.0 + judged;
        let id = self.language == UiLanguage::Id;
        let part = |count: usize, one: &str, many: &str, id_text: &str| {
            (count > 0).then(|| match (id, count) {
                (true, _) => format!("{count} {id_text}"),
                (false, 1) => format!("1 {one}"),
                (false, _) => format!("{count} {many}"),
            })
        };
        let parts = [
            part(
                talks,
                "needs an AI connection.",
                "need an AI connection.",
                "butuh sambungan AI.",
            ),
            if mute.1 {
                part(
                    mute.0,
                    "needs Lumi's voice, which you can set up in Settings.",
                    "need Lumi's voice, which you can set up in Settings.",
                    "butuh suara Lumi, yang bisa disiapkan di Pengaturan.",
                )
            } else {
                part(
                    mute.0,
                    "needs sound, which this version does not have yet.",
                    "need sound, which this version does not have yet.",
                    "butuh suara, yang belum ada di versi ini.",
                )
            },
            part(
                judged,
                "judges how you speak, which this version cannot do yet.",
                "judge how you speak, which this version cannot do yet.",
                "menilai caramu berbicara, yang belum bisa dilakukan versi ini.",
            ),
        ];
        let whole = part(
            all,
            "task was left out.",
            "tasks were left out.",
            "tugas dilewati.",
        );
        let lines: Vec<String> = whole
            .into_iter()
            .chain(parts.into_iter().flatten())
            .collect();
        (!lines.is_empty()).then(|| lines.join(" "))
    }

    pub fn nth_word(&self, nth: usize) -> String {
        self.by(format!("Word {nth}"), format!("Kata {nth}"))
    }

    pub fn plays_left(&self, left: u32) -> String {
        match left {
            0 => self.by(
                "No more plays".into(),
                "Sudah tidak bisa diputar lagi".into(),
            ),
            1 => self.by("1 play left".into(), "Bisa diputar 1 kali lagi".into()),
            _ => self.by(
                format!("{left} plays left"),
                format!("Bisa diputar {left} kali lagi"),
            ),
        }
    }

    /// Bytes as people see them in a download, rounded up.
    pub fn megabytes(&self, bytes: u64) -> String {
        format!("{} MB", bytes.div_ceil(1_000_000))
    }

    pub fn licence(&self, name: &str) -> String {
        self.by(format!("{name} licence"), format!("Lisensi {name}"))
    }

    pub fn fetch(&self, bytes: u64) -> String {
        let size = self.megabytes(bytes);
        self.by(
            format!("Agree and download ({size})"),
            format!("Setuju dan unduh ({size})"),
        )
    }

    pub fn fetched(&self, got: u64, total: u64) -> String {
        let (got, total) = (got / 1_000_000, self.megabytes(total));
        self.by(
            format!("{got} of {total} downloaded"),
            format!("{got} dari {total} sudah terunduh"),
        )
    }

    pub fn fault(&self, part: Option<EngineFaultView>) -> &'static str {
        match part {
            Some(EngineFaultView::Microphone) => self.fault_microphone,
            Some(EngineFaultView::SpeechRecognition) => self.fault_hearing,
            Some(EngineFaultView::SpeechSynthesis) => self.fault_speaking,
            Some(EngineFaultView::Playback) => self.fault_speaker,
            None => self.voice_failed,
        }
    }

    pub fn words(&self, count: usize, min: u32, max: u32) -> String {
        match self.language {
            UiLanguage::En => format!("{count} words. Aim for {min} to {max}."),
            UiLanguage::Id => format!("{count} kata. Usahakan {min} sampai {max}."),
        }
    }

    fn by(&self, en: String, id: String) -> String {
        match self.language {
            UiLanguage::En => en,
            UiLanguage::Id => id,
        }
    }

    pub fn right_count(&self, right: u32, total: u32) -> String {
        self.by(
            format!("{right} of {total} correct"),
            format!("{right} dari {total} benar"),
        )
    }

    pub fn word_count(&self, count: usize) -> String {
        self.by(format!("{count} words"), format!("{count} kata"))
    }

    pub fn band(&self, band: f64) -> String {
        self.by(format!("{band} of 4"), format!("{band} dari 4"))
    }

    pub fn times(&self, count: i64) -> String {
        self.by(
            if count == 1 {
                "once".to_owned()
            } else {
                format!("{count} times")
            },
            format!("{count} kali"),
        )
    }

    /// `aloud`: they were spoken.
    pub fn messages(&self, count: u32, aloud: bool) -> String {
        if aloud {
            return self.by(
                format!("Times you spoke: {count}"),
                format!("Giliran bicaramu: {count}"),
            );
        }
        self.by(
            format!("Messages you wrote: {count}"),
            format!("Pesan yang kamu tulis: {count}"),
        )
    }

    /// What changed since the first draft.
    pub fn compared(&self, fixed: usize, left: usize, new: usize) -> String {
        self.by(
            format!("Since your first draft: {fixed} fixed, {left} still there, {new} new."),
            format!("Dibanding draf pertamamu: {fixed} sudah benar, {left} masih ada, {new} baru."),
        )
    }

    pub fn passed_of(&self, passed: usize, total: usize) -> String {
        self.by(
            format!("{passed} of {total}"),
            format!("{passed} dari {total}"),
        )
    }

    pub fn exported(&self, path: &str) -> String {
        self.by(format!("Saved as {path}"), format!("Tersimpan di {path}"))
    }

    pub fn version(&self, version: &str) -> String {
        self.by(format!("Version {version}"), format!("Versi {version}"))
    }

    /// The calendar day, on this computer's clock, of a stored UTC time.
    pub fn date(&self, stamp: &str) -> String {
        let Ok(at) = DateTime::parse_from_rfc3339(stamp) else {
            return stamp.to_owned();
        };
        let at = at.with_timezone(&Local);
        const EN: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        const ID: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
        ];
        let names = match self.language {
            UiLanguage::En => EN,
            UiLanguage::Id => ID,
        };
        let month = usize::try_from(at.month0()).ok().and_then(|m| names.get(m));
        format!("{} {} {}", at.day(), month.unwrap_or(&""), at.year())
    }

    pub fn session_kind(&self, kind: SessionKind) -> &'static str {
        match kind {
            SessionKind::Lesson => self.kind_lesson,
            SessionKind::Conversation => self.kind_conversation,
            SessionKind::TextChat => self.kind_chat,
            SessionKind::Writing => self.kind_writing,
            SessionKind::Reading => self.kind_reading,
            SessionKind::Drill => self.kind_drill,
            SessionKind::Review => self.kind_review,
            SessionKind::Checkpoint => self.kind_checkpoint,
            SessionKind::Placement => self.kind_placement,
        }
    }

    /// The level and what stands behind it. A level is never shown without the
    /// word "estimate", how sure it is, and the number of scored tasks.
    pub fn estimate(&self, estimate: Option<&SkillEstimateView>) -> (Option<String>, String) {
        let tasks = estimate.map_or(0, |e| e.evidence_count);
        let count = match (self.language, tasks) {
            (UiLanguage::En, 1) => "1 scored task".to_owned(),
            (UiLanguage::En, n) => format!("{n} scored tasks"),
            (UiLanguage::Id, n) => format!("{n} tugas yang dinilai"),
        };
        let known = estimate
            .filter(|e| e.status != EstimateStatus::InsufficientEvidence && e.evidence_count > 0)
            .and_then(|e| Some((e, e.level?, e.confidence?)));
        let Some((estimate, level, confidence)) = known else {
            return (None, format!("{}. {count}.", self.not_enough));
        };
        let sure = match (self.language, confidence) {
            (UiLanguage::En, c) if c < 0.6 => "low confidence",
            (UiLanguage::En, c) if c <= 0.75 => "medium confidence",
            (UiLanguage::En, _) => "high confidence",
            (UiLanguage::Id, c) if c < 0.6 => "keyakinan rendah",
            (UiLanguage::Id, c) if c <= 0.75 => "keyakinan sedang",
            (UiLanguage::Id, _) => "keyakinan tinggi",
        };
        let name = match level {
            EstimateLevel::PreA1 => self.by("Working towards A1".into(), "Sedang menuju A1".into()),
            EstimateLevel::A1 => "A1".to_owned(),
            EstimateLevel::A2 => "A2".to_owned(),
            EstimateLevel::B1 => "B1".to_owned(),
            EstimateLevel::B2 => "B2".to_owned(),
            EstimateLevel::C1 => "C1".to_owned(),
            EstimateLevel::C2 => "C2".to_owned(),
        };
        let source = match estimate.status {
            EstimateStatus::PlacementOnly => self.by(
                " from the placement test".into(),
                " dari tes penempatan".into(),
            ),
            _ => String::new(),
        };
        let line = self.by(
            format!("Estimate{source}, {sure}, based on {count}."),
            format!("Perkiraan{source}, {sure}, dari {count}."),
        );
        (Some(name), line)
    }

    /// What went wrong, in words a learner can act on.
    pub fn problem(&self, error: &anyhow::Error) -> String {
        match error.downcast_ref::<CoreError>() {
            Some(error) => self.code(error.code()).to_owned(),
            None => format!("{} ({error:#})", self.error_internal),
        }
    }

    pub fn code(&self, code: ErrorCode) -> &'static str {
        match code {
            ErrorCode::NotFound => self.error_missing,
            ErrorCode::InvalidInput | ErrorCode::ReadOnly => self.error_input,
            ErrorCode::Busy | ErrorCode::Conflict | ErrorCode::ShuttingDown => self.error_busy,
            ErrorCode::NotAvailable | ErrorCode::LicenceNotAccepted => self.error_unavailable,
            ErrorCode::ProviderNotConfigured => self.error_no_ai,
            ErrorCode::Storage => self.error_storage,
            ErrorCode::Internal => self.error_internal,
        }
    }

    pub fn probe(&self, kind: ProbeFailureKind) -> &'static str {
        match kind {
            ProbeFailureKind::Cancelled => self.fail_cancelled,
            ProbeFailureKind::Timeout => self.fail_timeout,
            ProbeFailureKind::Network => self.fail_network,
            ProbeFailureKind::Auth => self.fail_auth,
            ProbeFailureKind::RateLimited => self.fail_rate,
            ProbeFailureKind::ProviderError => self.fail_provider,
            ProbeFailureKind::UnexpectedReply => self.fail_reply,
            ProbeFailureKind::Configuration => self.fail_setup,
        }
    }

    /// The name of a kind of mistake (`contracts/turn_analysis.schema.json`) or
    /// of a part of a rubric. A name that is not known is shown as it came.
    pub fn category(&self, code: &str) -> String {
        let (en, id) = match code {
            "verb_tense" => ("Verb tense", "Bentuk waktu"),
            "verb_form" => ("Verb form", "Bentuk kata kerja"),
            "subject_verb_agreement" => ("Subject and verb", "Kesesuaian subjek dan kata kerja"),
            "copula" => ("Am, is, are", "Am, is, are"),
            "article" => ("A, an, the", "A, an, the"),
            "preposition" => ("Preposition", "Kata depan"),
            "plural_number" => ("Singular or plural", "Tunggal atau jamak"),
            "pronoun" => ("Pronoun", "Kata ganti"),
            "word_order" => ("Word order", "Urutan kata"),
            "question_formation" => ("Making questions", "Membuat pertanyaan"),
            "negation" => ("Negative sentences", "Kalimat negatif"),
            "modal" => ("Can, must, should", "Can, must, should"),
            "conditional" => ("If sentences", "Kalimat if"),
            "passive" => ("Passive", "Kalimat pasif"),
            "relative_clause" => ("Who, which, that", "Who, which, that"),
            "comparison" => ("Comparing", "Perbandingan"),
            "quantifier_countability" => ("Much, many, some", "Much, many, some"),
            "linking" => ("Linking words", "Kata penghubung"),
            "word_choice" => ("Word choice", "Pilihan kata"),
            "collocation" => ("Words that go together", "Pasangan kata"),
            "word_form" => ("Word form", "Bentuk kata"),
            "l1_transfer" => ("Translated from Indonesian", "Terbawa bahasa Indonesia"),
            "register" => ("Formal or casual", "Formal atau santai"),
            "missing_word" => ("Missing word", "Kata yang kurang"),
            "extra_word" => ("Extra word", "Kata yang berlebih"),
            "spelling" => ("Spelling", "Ejaan"),
            "punctuation" => ("Punctuation", "Tanda baca"),
            "unclear_meaning" => ("Unclear meaning", "Makna kurang jelas"),
            "range" => ("Range", "Keragaman bahasa"),
            "accuracy" => ("Accuracy", "Ketepatan"),
            "fluency" => ("Fluency", "Kelancaran"),
            "interaction" => ("Interaction", "Interaksi"),
            "coherence" => ("Coherence", "Keterpaduan"),
            "task_achievement" => ("Doing the task", "Menjawab tugas"),
            other => return other.replace('_', " "),
        };
        self.by(en.to_owned(), id.to_owned())
    }
}
