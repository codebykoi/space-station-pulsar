## SuspicionGui.xaml.cs

# Shown when clicking your Role Button in Suspicion
suspicion-ally-count-display = {$allyCount ->
        [0] У вас нет союзников
        [one] Ваш союзник: {$allyNames}
        [few] Ваши союзники: {$allyNames}
        [many] Ваши союзники: {$allyNames}
       *[other] Ваши союзники: {$allyNames}
    }
