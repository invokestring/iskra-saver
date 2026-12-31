local LISTEN = '127.0.0.1:3301'
local APP_USER = 'iskra'
local APP_PASSWORD = os.getenv("ISKRA_TARANTOOL_PASSWORD")
assert(APP_PASSWORD and #APP_PASSWORD > 0, "missing ISKRA_TARANTOOL_PASSWORD")

box.cfg({
    listen = LISTEN,
    memtx_memory = 128 * 1024 * 1024,
    checkpoint_interval = 3600,
    checkpoint_count = 2,
    wal_max_size = 32 * 1024 * 1024,
    readahead = 64 * 1024,
    log_level = 'info',
})

local function nullable(name, kind)
    return { name = name, type = kind, is_nullable = true }
end

local function field(name, kind)
    return { name = name, type = kind }
end

local function space(name, format)
    local created = box.schema.space.create(name, { if_not_exists = true, engine = 'memtx' })
    created:format(format)
    return created
end

local function index(target, name, parts, options)
    local settings = { parts = parts, if_not_exists = true, unique = true, type = 'tree' }
    for key, value in pairs(options or {}) do
        settings[key] = value
    end
    target:create_index(name, settings)
end

local function sequence_index(target, sequence_name)
    box.schema.sequence.create(sequence_name, { if_not_exists = true })
    index(target, 'primary', { { field = 'id', type = 'unsigned' } }, { sequence = sequence_name })
end

local function create_schema()
    local settings = space('settings', { field('key', 'string'), field('value', 'string') })
    index(settings, 'primary', { 'key' })

    local users = space('users', {
        field('user_id', 'integer'),
        nullable('username', 'string'),
        nullable('first_name', 'string'),
        nullable('last_name', 'string'),
        nullable('private_chat_id', 'integer'),
        nullable('is_premium', 'boolean'),
        nullable('bot_blocked', 'boolean'),
        nullable('bot_blocked_at', 'unsigned'),
        nullable('blocked_checked_at', 'unsigned'),
        nullable('subscribed', 'boolean'),
        nullable('subscription_notice_at', 'unsigned'),
        field('registered_at', 'unsigned'),
        field('last_seen_at', 'unsigned'),
    })
    index(users, 'primary', { 'user_id' })
    index(users, 'username', { { field = 'username', type = 'string', is_nullable = true } }, { unique = false })
    index(users, 'private_chat', { { field = 'private_chat_id', type = 'integer', is_nullable = true } }, { unique = false })

    local bans = space('bans', {
        field('id', 'unsigned'),
        nullable('user_id', 'integer'),
        nullable('username', 'string'),
        nullable('reason', 'string'),
        nullable('expires_at', 'unsigned'),
        field('active', 'boolean'),
        field('created_at', 'unsigned'),
    })
    sequence_index(bans, 'bans_id')
    index(bans, 'user', { { field = 'user_id', type = 'integer', is_nullable = true } }, { unique = false })
    index(bans, 'username', { { field = 'username', type = 'string', is_nullable = true } }, { unique = false })

    local usage = space('command_usage', {
        field('user_id', 'integer'),
        field('command', 'string'),
        field('usage_count', 'unsigned'),
        field('first_used_at', 'unsigned'),
        field('last_used_at', 'unsigned'),
    })
    index(usage, 'primary', { 'user_id', 'command' })

    local invocations = space('command_invocations', {
        field('id', 'unsigned'),
        field('user_id', 'integer'),
        field('command', 'string'),
        field('used_at', 'unsigned'),
    })
    sequence_index(invocations, 'command_invocations_id')
    index(invocations, 'lookup', { 'user_id', 'command', 'used_at' }, { unique = false })
    index(invocations, 'used_at', { 'used_at' }, { unique = false })

    local responder = space('auto_responder', {
        field('owner_user_id', 'integer'),
        field('enabled', 'boolean'),
        nullable('text', 'string'),
        nullable('entities_json', 'string'),
        nullable('media_kind', 'string'),
        nullable('media_file_id', 'string'),
        nullable('buttons_json', 'string'),
        nullable('configured_at', 'unsigned'),
    })
    index(responder, 'primary', { 'owner_user_id' })

    local responder_chats = space('auto_responder_chats', {
        field('owner_user_id', 'integer'),
        field('connection_id', 'string'),
        field('chat_id', 'integer'),
        nullable('last_auto_reply_at', 'unsigned'),
        nullable('last_owner_message_at', 'unsigned'),
        field('updated_at', 'unsigned'),
    })
    index(responder_chats, 'primary', { 'owner_user_id', 'connection_id', 'chat_id' })
    index(responder_chats, 'updated_at', { 'updated_at' }, { unique = false })

    local timers = space('timers', {
        field('owner_user_id', 'integer'),
        field('enabled', 'boolean'),
        nullable('timezone_id', 'string'),
        nullable('timezone_label', 'string'),
        nullable('format_key', 'string'),
        nullable('position_key', 'string'),
        nullable('base_first_name', 'string'),
        nullable('base_last_name', 'string'),
        nullable('configured_at', 'unsigned'),
    })
    index(timers, 'primary', { 'owner_user_id' })

    local accounts = space('accounts', {
        field('owner_user_id', 'integer'),
        field('onliner_enabled', 'boolean'),
        nullable('session', 'varbinary'),
        nullable('phone_mask', 'string'),
        nullable('account_user_id', 'integer'),
        nullable('account_label', 'string'),
        nullable('configured_at', 'unsigned'),
    })
    index(accounts, 'primary', { 'owner_user_id' })

    local owner_blocked = space('owner_blocked', {
        field('owner_user_id', 'integer'),
        field('counterpart_user_id', 'integer'),
        field('blocked_at', 'unsigned'),
    })
    index(owner_blocked, 'primary', { 'owner_user_id', 'counterpart_user_id' })

    local stickers = space('sticker_cleaner', {
        field('owner_user_id', 'integer'),
        field('enabled', 'boolean'),
        field('skip_own', 'boolean'),
        field('removed', 'unsigned'),
    })
    index(stickers, 'primary', { 'owner_user_id' })

    local cards = space('card_targets', {
        field('id', 'unsigned'),
        field('owner_user_id', 'integer'),
        field('chat_ref', 'string'),
        nullable('title', 'string'),
        field('command', 'string'),
        field('interval_seconds', 'unsigned'),
        field('enabled', 'boolean'),
        nullable('next_attempt_at', 'unsigned'),
        nullable('last_attempt_at', 'unsigned'),
        nullable('last_result', 'string'),
    })
    sequence_index(cards, 'card_targets_id')
    index(cards, 'owner', { 'owner_user_id', 'id' })

    local controls = space('chat_controls', {
        field('connection_id', 'string'),
        field('chat_id', 'integer'),
        field('muted', 'boolean'),
    })
    index(controls, 'primary', { 'connection_id', 'chat_id' })

    local connections = space('business_connections', {
        field('connection_id', 'string'),
        field('user_id', 'integer'),
        field('user_chat_id', 'integer'),
        field('user_name', 'string'),
        field('connected_at', 'unsigned'),
        field('can_reply', 'boolean'),
        field('can_delete_all_messages', 'boolean'),
        field('can_delete_sent_messages', 'boolean'),
        field('can_edit_name', 'boolean'),
        field('can_view_gifts_and_stars', 'boolean'),
    })
    index(connections, 'primary', { 'connection_id' })
    index(connections, 'user', { 'user_id' }, { unique = false })
end

local function primary_key(target, row)
    local key = {}
    for position, part in ipairs(target.index.primary.parts) do
        key[position] = row[part.fieldno]
    end
    return key
end

local function replace_owner_rows(space_name, owner_user_id, rows)
    local target = box.space[space_name]
    box.begin()
    for _, existing in target.index.primary:pairs({ owner_user_id }, { iterator = 'EQ' }) do
        target:delete(primary_key(target, existing))
    end
    for _, row in ipairs(rows) do
        target:insert(row)
    end
    box.commit()
end

function iskra_replace_owner_blocked(owner_user_id, counterparts, now)
    local rows = {}
    for _, counterpart in ipairs(counterparts) do
        table.insert(rows, { owner_user_id, counterpart, now })
    end
    replace_owner_rows('owner_blocked', owner_user_id, rows)
    return true
end

function iskra_touch_user(user_id, username, first_name, last_name, private_chat_id, is_premium, now, subscribed)
    local users = box.space.users
    box.begin()
    if username ~= nil then
        for _, holder in users.index.username:pairs({ username }, { iterator = 'EQ' }) do
            if holder.user_id ~= user_id then
                users:update({ holder.user_id }, { { '=', 'username', box.NULL } })
            end
        end
    end
    local previous = users:get({ user_id })
    if subscribed == nil and previous ~= nil then
        subscribed = previous.subscribed
    end
    if subscribed == nil then
        subscribed = box.NULL
    end
    local current
    if previous == nil then
        current = users:insert({
            user_id, username, first_name, last_name, private_chat_id, is_premium,
            box.NULL, box.NULL, box.NULL, subscribed, box.NULL, now, now,
        })
    else
        local chat = private_chat_id
        if chat == nil then
            chat = previous.private_chat_id or box.NULL
        end
        current = users:update({ user_id }, {
            { '=', 'username', username },
            { '=', 'first_name', first_name },
            { '=', 'last_name', last_name },
            { '=', 'private_chat_id', chat },
            { '=', 'is_premium', is_premium },
            { '=', 'subscribed', subscribed },
            { '=', 'last_seen_at', now },
        })
    end
    box.commit()
    return { previous, current }
end

local function ban_is_live(ban, now)
    return ban.active and (ban.expires_at == nil or ban.expires_at > now)
end

local function newest_live_ban(iterator_source, key, now, accept)
    local found
    for _, ban in iterator_source:pairs({ key }, { iterator = 'EQ' }) do
        if ban_is_live(ban, now) and accept(ban) and (found == nil or ban.created_at >= found.created_at) then
            found = ban
        end
    end
    return found
end

local function any_ban()
    return true
end

local function unbound_ban(ban)
    return ban.user_id == nil
end

function iskra_resolve_ban(user_id, username, now)
    local bans = box.space.bans
    if user_id ~= nil then
        local by_id = newest_live_ban(bans.index.user, user_id, now, any_ban)
        if by_id ~= nil then
            return by_id
        end
    end
    if username == nil then
        return box.NULL
    end
    local by_name = newest_live_ban(bans.index.username, username, now, unbound_ban)
    if by_name == nil then
        return box.NULL
    end
    if user_id == nil then
        return by_name
    end
    return bans:update({ by_name.id }, { { '=', 'user_id', user_id } })
end

function iskra_lift_bans(user_id, username, now)
    local bans = box.space.bans
    local lifted = {}
    local function collect(index_name, key)
        if key == nil then
            return
        end
        for _, ban in bans.index[index_name]:pairs({ key }, { iterator = 'EQ' }) do
            if ban_is_live(ban, now) then
                lifted[ban.id] = true
            end
        end
    end
    collect('user', user_id)
    collect('username', username)
    local count = 0
    box.begin()
    for id in pairs(lifted) do
        bans:update({ id }, { { '=', 'active', false } })
        count = count + 1
    end
    box.commit()
    return count
end

local function purge_before(space_name, index_name, cutoff)
    local target = box.space[space_name]
    local doomed = target.index[index_name]:select({ cutoff }, { iterator = 'LT', limit = 50000 })
    box.begin()
    for _, row in ipairs(doomed) do
        target:delete(primary_key(target, row))
    end
    box.commit()
    return #doomed
end

function iskra_purge(cutoffs)
    return {
        purge_before('command_invocations', 'used_at', cutoffs.command_invocations),
        purge_before('auto_responder_chats', 'updated_at', cutoffs.auto_responder_chats),
    }
end

function iskra_private_users()
    return box.space.users.index.private_chat:count({ box.NULL }, { iterator = 'GT' })
end

local function remove_for_owner(space_name, index_name, owner)
    local target = box.space[space_name]
    for _, row in target.index[index_name]:pairs({ owner }, { iterator = 'EQ' }) do
        target:delete(primary_key(target, row))
    end
end

function iskra_erase_owner(owner)
    return box.atomic(function()
        if box.space.business_connections.index.user:count({ owner }, { iterator = 'EQ' }) > 0 then
            return false
        end
        for _, name in ipairs({ 'users', 'accounts', 'auto_responder', 'timers', 'sticker_cleaner', 'cache_day' }) do
            box.space[name]:delete({ owner })
        end
        remove_for_owner('command_usage', 'primary', owner)
        remove_for_owner('auto_responder_chats', 'primary', owner)
        remove_for_owner('owner_blocked', 'primary', owner)
        remove_for_owner('card_targets', 'owner', owner)
        return true
    end)
end

local function review_legacy_data(apply)
    local users, connections = box.space.users, box.space.business_connections
    local profiles, replies = 0, 0
    local function has_owner(index, id)
        return index:count({ id }, { iterator = 'EQ' }) > 0
    end
    for _, row in users.index.private_chat:pairs({ box.NULL }, { iterator = 'EQ' }) do
        local id = row.user_id
        if row.private_chat_id == nil and row.subscribed == nil
            and not has_owner(connections.index.user, id)
            and not has_owner(box.space.command_usage.index.primary, id)
            and not has_owner(box.space.card_targets.index.owner, id)
            and not box.space.auto_responder:get({ id })
            and not box.space.accounts:get({ id })
            and not box.space.timers:get({ id })
            and not box.space.sticker_cleaner:get({ id })
            and not box.space.cache_day:get({ id }) then
            profiles = profiles + 1
            if apply then users:delete({ id }) end
        end
    end
    for _, row in box.space.card_targets:pairs() do
        if row.last_result ~= nil then
            replies = replies + 1
            if apply then
                box.space.card_targets:update({ row.id }, { { '=', 'last_result', box.NULL } })
            end
        end
    end
    print(('Legacy privacy cleanup (%s): %d contact profiles, %d card results'):format(
        apply and 'applied' or 'preview', profiles, replies))
end

local APP_FUNCTIONS = {
    'iskra_replace_owner_blocked',
    'iskra_touch_user',
    'iskra_resolve_ban',
    'iskra_lift_bans',
    'iskra_purge',
    'iskra_private_users',
    'iskra_erase_owner',
}

local APP_SPACES = {
    'settings', 'users', 'bans', 'command_usage', 'command_invocations', 'auto_responder',
    'auto_responder_chats', 'timers', 'accounts', 'owner_blocked',
    'sticker_cleaner', 'card_targets',
    'chat_controls', 'business_connections', 'cache_day',
}

local APP_SEQUENCES = { 'bans_id', 'command_invocations_id', 'card_targets_id' }

local function grant_application_user()
    box.schema.user.create(APP_USER, { password = APP_PASSWORD, if_not_exists = true })
    box.schema.user.passwd(APP_USER, APP_PASSWORD)
    for _, name in ipairs({ 'owned_gifts', 'claims', 'claimer' }) do
        if box.space[name] ~= nil then
            box.schema.user.revoke(APP_USER, 'read,write', 'space', name, { if_exists = true })
        end
    end
    for _, name in ipairs({ 'iskra_replace_owned_gifts', 'iskra_reserve_claim', 'iskra_mark_interrupted_claims',
                            'iskra_claim_stats', 'iskra_counts', 'iskra_summary' }) do
        if box.func[name] ~= nil then
            box.schema.user.revoke(APP_USER, 'execute', 'function', name, { if_exists = true })
        end
    end
    if box.sequence.claims_id ~= nil then
        box.schema.user.revoke(APP_USER, 'read,write', 'sequence', 'claims_id', { if_exists = true })
    end
    for _, name in ipairs(APP_SPACES) do
        box.schema.user.grant(APP_USER, 'read,write', 'space', name, { if_not_exists = true })
    end
    for _, name in ipairs(APP_SEQUENCES) do
        box.schema.user.grant(APP_USER, 'read,write', 'sequence', name, { if_not_exists = true })
    end
    for _, name in ipairs(APP_FUNCTIONS) do
        box.schema.func.create(name, { if_not_exists = true })
        box.schema.user.grant(APP_USER, 'execute', 'function', name, { if_not_exists = true })
    end
end

box.once('iskra-schema-v1', create_schema)
box.once('iskra-privacy-v1', function()
    local limited = space('cache_day', { field('owner_user_id', 'integer') })
    index(limited, 'primary', { 'owner_user_id' })
end)
box.space.business_connections:on_replace(function(old, new)
    if old and (not new or old.user_id ~= new.user_id) then
        remove_for_owner('chat_controls', 'primary', old.connection_id)
        local chats = box.space.auto_responder_chats
        for _, row in chats.index.primary:pairs({ old.user_id, old.connection_id }, { iterator = 'EQ' }) do
            chats:delete(primary_key(chats, row))
        end
    end
end)
grant_application_user()
local cleanup = os.getenv('ISKRA_LEGACY_CLEANUP')
if cleanup == 'preview' then
    review_legacy_data(false)
elseif cleanup == 'apply' then
    box.once('iskra-legacy-privacy-cleanup-v1', review_legacy_data, true)
end
