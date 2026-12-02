objective-devour-unique-identity-name = { $count ->
        [one] Поглотите {$count} уникального гуманоида.
       *[other] Поглотите {$count} уникальных гуманоидов.
    }
objective-devour-unique-identity-description = { $count ->
        [one] Мы должны поглотить {$count} разного гуманоида, чтобы прокормиться.
       *[other] Мы должны поглотить {$count} разных гуманоидов, чтобы прокормиться.
    }
objective-gain-unique-identity-name = { $count ->
        [one] Извлеките {$count} уникальную последовательность ДНК.
        [few] Извлеките {$count} уникальные последовательности ДНК.
       *[other] Извлеките {$count} уникальных последовательностей ДНК.
    }
objective-gain-unique-identity-description = { $count ->
        [one] Мы должны извлечь {$count} разную последовательность ДНК, чтобы оставаться незамеченными — поглощая жертв или иным способом.
        [few] Мы должны извлечь {$count} разные последовательности ДНК, чтобы оставаться незамеченными — поглощая жертв или иным способом.
       *[other] Мы должны извлечь {$count} разных последовательностей ДНК, чтобы оставаться незамеченными — поглощая жертв или иным способом.
    }

objective-escape-identity-title = Сбегите в облике {$targetName}, {CAPITALIZE($job)}.

objective-escape-department-title = Сбегите в составе отдела {CAPITALIZE($department)}.
