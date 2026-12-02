### Locale for wielding items; i.e. two-handing them

wieldable-verb-text-wield = Взять в обе руки
wieldable-verb-text-unwield = Взять одной рукой

wieldable-component-successful-wield = Вы берёте { $item } в обе руки.
wieldable-component-failed-wield = Вы отпускаете { $item }.
wieldable-component-successful-wield-other = { CAPITALIZE($user) } берёт { $item } в обе руки.
wieldable-component-failed-wield-other = { CAPITALIZE($user) } отпускает { $item }.
wieldable-component-blocked-wield = { CAPITALIZE($blocker) } мешает вам взять { $item } в обе руки.

wieldable-component-no-hands = У вас недостаточно рук!
wieldable-component-not-enough-free-hands = {$number ->
        [one] Вам нужна свободная рука, чтобы взять { $item } в обе руки.
        [few] Вам нужно { $number } свободные руки, чтобы взять { $item } в обе руки.
        [many] Вам нужно { $number } свободных рук, чтобы взять { $item } в обе руки.
       *[other] Вам нужно { $number } свободных рук, чтобы взять { $item } в обе руки.
    }
wieldable-component-not-in-hands = { CAPITALIZE($item) } не в ваших руках!

wieldable-component-requires = Этот предмет нужно держать двумя руками: { CAPITALIZE($item) }.

gunwieldbonus-component-examine = При удержании двумя руками точность этого оружия повышается.

gunrequireswield-component-examine = Стрелять из этого оружия можно только держа его двумя руками.
