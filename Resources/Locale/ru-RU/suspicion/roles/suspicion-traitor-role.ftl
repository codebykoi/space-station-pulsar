# Shown when greeted with the Suspicion role
suspicion-role-greeting = Ты — {$roleName}!

# Shown when greeted with the Suspicion role
suspicion-objective = Цель: {$objectiveText}

# Shown when greeted with the Suspicion role
suspicion-partners-in-crime = {$partnersCount ->
    [0] Ты сам по себе. Удачи!
    [one] Твой подельник: {$partnerNames}.
    [few] Твои подельники: {$partnerNames}.
    [many] Твои подельники: {$partnerNames}.
    *[other] Твои подельники: {$partnerNames}.
    }
