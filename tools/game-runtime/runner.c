#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

typedef void Mono;

static void (*mono_set_dirs)(const char *, const char *);
static void (*mono_set_assemblies_path)(const char *);
static Mono *(*mono_jit_init_version)(const char *, const char *);
static void (*mono_add_internal_call)(const char *, const void *);
static Mono *(*mono_domain_assembly_open)(Mono *, const char *);
static int (*mono_jit_exec)(Mono *, Mono *, int, char **);
static char *(*mono_string_to_utf8)(Mono *);
static Mono *(*mono_string_new)(Mono *, const char *);
static Mono *(*mono_domain_get)(void);
static Mono *(*mono_array_new)(Mono *, Mono *, uintptr_t);
static Mono *(*mono_get_string_class)(void);
static char *(*mono_array_addr_with_size)(Mono *, int, uintptr_t);
static void (*g_free)(void *);

#define MOST_ANSWERS 4096

static struct {
    char name[64];
    float number;
    char text[1024];
} answers[MOST_ANSWERS];
static int answer_count;

static int named(const char *name) {
    for (int i = 0; i < answer_count; i++)
        if (!strcmp(answers[i].name, name)) return i;
    if (answer_count == MOST_ANSWERS || strlen(name) >= sizeof answers[0].name) {
        fprintf(stderr, "no room for the answer %s\n", name);
        exit(1);
    }
    strcpy(answers[answer_count].name, name);
    return answer_count++;
}

static int asked(Mono *name) {
    char *text = mono_string_to_utf8(name);
    int found = named(text);
    g_free(text);
    return found;
}

static int asked_preference(Mono *key) {
    char name[64];
    char *text = mono_string_to_utf8(key);
    snprintf(name, sizeof name, "preference %s", text);
    g_free(text);
    return named(name);
}

static int asked_by_number(const char *kind, int number) {
    char name[64];
    snprintf(name, sizeof name, "%s %d", kind, number);
    return named(name);
}

static void set_number(Mono *name, float value) { answers[asked(name)].number = value; }

static void set_text(Mono *name, Mono *value) {
    char *text = mono_string_to_utf8(value);
    snprintf(answers[asked(name)].text, sizeof answers[0].text, "%s", text);
    g_free(text);
}

static float realtime_since_startup(void) { return answers[named("realtimeSinceStartup")].number; }
static float fixed_delta_time(void) { return answers[named("fixedDeltaTime")].number; }
static float time_scale(void) { return answers[named("timeScale")].number; }
static float axis_raw(Mono *name) { return answers[asked(name)].number; }
static uint8_t key_named(Mono *name) { return answers[asked(name)].number != 0; }
static uint8_t key(int code) { return answers[asked_by_number("key", code)].number != 0; }
static uint8_t mouse_button(int button) { return answers[asked_by_number("mouse button", button)].number != 0; }
static int platform(void) { return (int)answers[named("platform")].number; }
static Mono *unity_version(void) { return mono_string_new(mono_domain_get(), answers[named("unityVersion")].text); }
static int system_language(void) { return (int)answers[named("systemLanguage")].number; }

static int preference(Mono *key, int fallback) {
    int found = asked_preference(key);
    return *answers[found].text ? (int)answers[found].number : fallback;
}

static uint8_t set_preference(Mono *key, int value) {
    int found = asked_preference(key);
    answers[found].number = value;
    strcpy(answers[found].text, "set");
    return 1;
}

static void delete_preference(Mono *key) { *answers[asked_preference(key)].text = 0; }

static void log_message(int level, Mono *message, Mono *about) {
    char *text = mono_string_to_utf8(message);
    if (level != 3) fprintf(stderr, "%s\n", text);
    g_free(text);
}

static Mono *joystick_names(void) {
    char all[sizeof answers[0].text];
    strcpy(all, answers[named("joystickNames")].text);
    int count = 0;
    for (char *at = all; *at; at++) count += *at == '\n';
    Mono *names = mono_array_new(mono_domain_get(), mono_get_string_class(), count);
    char *name = all;
    for (int i = 0; i < count; i++) {
        char *end = strchr(name, '\n');
        *end = 0;
        *(Mono **)mono_array_addr_with_size(names, sizeof(void *), i) = mono_string_new(mono_domain_get(), name);
        name = end + 1;
    }
    return names;
}

struct pad {
    uint32_t packet;
    uint16_t buttons;
    uint8_t left_trigger, right_trigger;
    int16_t left_x, left_y, right_x, right_y;
};
static struct pad pads[4];
static int is_connected[4];
static float motors[4][2];

static void set_pad(int index, int connected, int buttons, int triggers, int left, int right) {
    is_connected[index] = connected;
    pads[index] = (struct pad){pads[index].packet + 1, buttons, triggers & 255, triggers >> 8 & 255, left & 0xffff, left >> 16, right & 0xffff, right >> 16};
}

__declspec(dllexport) uint32_t XInputGamePadGetState(uint32_t index, struct pad *state) {
    *state = pads[index];
    return is_connected[index] ? 0 : ERROR_DEVICE_NOT_CONNECTED;
}

__declspec(dllexport) void XInputGamePadSetState(uint32_t index, float left, float right) {
    motors[index][0] = left;
    motors[index][1] = right;
}

static float motor(int index, int side) { return motors[index][side]; }

static void answer(Mono *name, const void *call) {
    char *text = mono_string_to_utf8(name);
    mono_add_internal_call(text, call);
    g_free(text);
}

static void *same(void *own) { return own; }

#define STEAM(CALL) \
    CALL(SteamClient_) \
    CALL(ISteamUser_GetSteamID) \
    CALL(ISteamUtils_GetServerRealTime) \
    CALL(ISteamFriends_GetPersonaName) \
    CALL(ISteamFriends_GetFriendPersonaName) \
    CALL(ISteamFriends_RequestUserInformation) \
    CALL(ISteamFriends_GetSmallFriendAvatar) \
    CALL(ISteamUtils_GetImageRGBA) \
    CALL(RegisterCallback) \
    CALL(UnregisterCallback) \
    CALL(RegisterCallResult) \
    CALL(UnregisterCallResult) \
    CALL(ISteamNetworking_SendP2PPacket) \
    CALL(ISteamNetworking_IsP2PPacketAvailable) \
    CALL(ISteamNetworking_ReadP2PPacket) \
    CALL(ISteamNetworking_AcceptP2PSessionWithUser) \
    CALL(ISteamNetworking_CloseP2PSessionWithUser) \
    CALL(ISteamNetworking_GetP2PSessionState) \
    CALL(ISteamMatchmaking_AddRequestLobbyListDistanceFilter) \
    CALL(ISteamMatchmaking_RequestLobbyList) \
    CALL(ISteamMatchmaking_GetLobbyByIndex) \
    CALL(ISteamMatchmaking_CreateLobby) \
    CALL(ISteamMatchmaking_JoinLobby) \
    CALL(ISteamMatchmaking_LeaveLobby) \
    CALL(ISteamMatchmaking_GetLobbyOwner) \
    CALL(ISteamMatchmaking_GetNumLobbyMembers) \
    CALL(ISteamMatchmaking_GetLobbyMemberByIndex) \
    CALL(ISteamMatchmaking_GetLobbyMemberLimit) \
    CALL(ISteamMatchmaking_GetLobbyData) \
    CALL(ISteamMatchmaking_SetLobbyData) \
    CALL(ISteamMatchmaking_SetLobbyJoinable) \
    CALL(ISteamMatchmaking_SetLobbyType) \
    CALL(ISteamUtils_GetAppID) \
    CALL(ISteamFriends_ActivateGameOverlayToWebPage) \
    CALL(ISteamUGC_GetItemState) \
    CALL(ISteamUGC_GetNumSubscribedItems) \
    CALL(ISteamUGC_GetSubscribedItems) \
    CALL(ISteamUGC_DownloadItem) \
    CALL(ISteamUGC_SubscribeItem) \
    CALL(ISteamUGC_UnsubscribeItem) \
    CALL(ISteamUGC_CreateQueryUGCDetailsRequest) \
    CALL(ISteamUGC_SendQueryUGCRequest) \
    CALL(ISteamUGC_GetQueryUGCResult) \
    CALL(ISteamUGC_CreateItem) \
    CALL(ISteamUGC_StartItemUpdate) \
    CALL(ISteamUGC_SetItemTitle) \
    CALL(ISteamUGC_SetItemDescription) \
    CALL(ISteamUGC_SetItemContent) \
    CALL(ISteamUGC_SetItemPreview) \
    CALL(ISteamUGC_SubmitItemUpdate) \
    CALL(Init) \
    CALL(Shutdown) \
    CALL(RestartAppIfNecessary) \
    CALL(RunCallbacks) \
    CALL(ISteamClient_SetWarningMessageHook) \
    CALL(ISteamRemoteStorage_UGCDownload) \
    CALL(ISteamRemoteStorage_UGCRead)

#define ENTRY(name) \
    const void *on_##name; \
    __asm__(".section .drectve\n.ascii \" -export:" #name "\"\n.text\n.globl " #name "\n" #name ":\njmp *on_" #name "(%rip)\n");
STEAM(ENTRY)

static void answer_steam(Mono *name, const void *call) {
#define SLOT(name) {#name, &on_##name},
    static const struct { const char *name; const void **slot; } slots[] = {STEAM(SLOT)};
    char *text = mono_string_to_utf8(name);
    size_t i = 0;
    while (i < sizeof slots / sizeof *slots && strcmp(slots[i].name, text)) i++;
    if (i == sizeof slots / sizeof *slots) {
        fprintf(stderr, "no call %s of Steam\n", text);
        exit(1);
    }
    *slots[i].slot = call;
    g_free(text);
}

static const struct { const char *name; const void *call; } calls[] = {
    {"Engine::Answer", answer},
    {"Engine::AnswerSteam", answer_steam},
    {"Engine::Address", same},
    {"Engine::At", same},
    {"Engine::SetNumber", set_number},
    {"Engine::SetText", set_text},
    {"Engine::SetPad", set_pad},
    {"Engine::Motor", motor},
    {"UnityEngine.Time::get_realtimeSinceStartup", realtime_since_startup},
    {"UnityEngine.Time::get_fixedDeltaTime", fixed_delta_time},
    {"UnityEngine.Time::get_timeScale", time_scale},
    {"UnityEngine.Input::GetAxisRaw", axis_raw},
    {"UnityEngine.Input::GetKeyString", key_named},
    {"UnityEngine.Input::GetKeyInt", key},
    {"UnityEngine.Input::GetMouseButton", mouse_button},
    {"UnityEngine.Input::GetJoystickNames", joystick_names},
    {"UnityEngine.Application::get_platform", platform},
    {"UnityEngine.Application::get_unityVersion", unity_version},
    {"UnityEngine.Application::get_systemLanguage", system_language},
    {"UnityEngine.PlayerPrefs::GetInt", preference},
    {"UnityEngine.PlayerPrefs::TrySetInt", set_preference},
    {"UnityEngine.PlayerPrefs::DeleteKey", delete_preference},
    {"UnityEngine.DebugLogHandler::Internal_Log", log_message},
};

int main(int count, char **arguments) {
    if (count < 3) {
        fprintf(stderr, "usage: runner GAME_DATA PROGRAM.exe [ARGUMENT...]\n");
        return 2;
    }
    char data[MAX_PATH], program[MAX_PATH], library[2 * MAX_PATH], managed[2 * MAX_PATH], settings[2 * MAX_PATH];
    if (!GetFullPathNameA(arguments[1], MAX_PATH, data, NULL) || !GetFullPathNameA(arguments[2], MAX_PATH, program, NULL)) return 1;
    snprintf(library, sizeof library, "%s\\Mono\\mono.dll", data);
    snprintf(managed, sizeof managed, "%s\\Managed", data);
    snprintf(settings, sizeof settings, "%s\\Mono\\etc", data);
    HMODULE mono = LoadLibraryA(library);
    if (!mono) {
        fprintf(stderr, "cannot load %s\n", library);
        return 1;
    }
#define FIND(function) \
    if (!(*(void **)&function = (void *)GetProcAddress(mono, #function))) return fprintf(stderr, "no " #function "\n"), 1
    FIND(mono_set_dirs);
    FIND(mono_set_assemblies_path);
    FIND(mono_jit_init_version);
    FIND(mono_add_internal_call);
    FIND(mono_domain_assembly_open);
    FIND(mono_jit_exec);
    FIND(mono_string_to_utf8);
    FIND(mono_string_new);
    FIND(mono_domain_get);
    FIND(mono_array_new);
    FIND(mono_get_string_class);
    FIND(mono_array_addr_with_size);
    FIND(g_free);
    mono_set_dirs(managed, settings);
    mono_set_assemblies_path(managed);
    Mono *domain = mono_jit_init_version("runner", "v2.0.50727");
    for (size_t i = 0; i < sizeof calls / sizeof *calls; i++) mono_add_internal_call(calls[i].name, calls[i].call);
    Mono *assembly = mono_domain_assembly_open(domain, program);
    if (!assembly) {
        fprintf(stderr, "cannot open %s\n", program);
        return 1;
    }
    return mono_jit_exec(domain, assembly, count - 2, arguments + 2);
}
