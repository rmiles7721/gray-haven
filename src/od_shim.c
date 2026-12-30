/* A thin layer between Gray Haven and OpenDoors, so the packed od_control
 * structure is only ever touched from C. */
#include "OpenDoor.h"
#include <string.h>
#include <stdio.h>
#include <stdlib.h>

static char message[160];
static volatile LONG message_ready = 0;
static char goodbye[96];
static int is_local = 0;

/* OpenDoors calls this from its timer thread with time and inactivity warnings.
 * They are shown inside the game instead of being printed over it. */
static void on_time_message(char *text)
{
    if (InterlockedCompareExchange(&message_ready, 0, 0) == 0) {
        strncpy(message, text, sizeof message - 1);
        InterlockedExchange(&message_ready, 1);
    }
}

/* Runs on every way out: quit, time up, inactivity, sysop hangup. */
static void on_exit_door(void)
{
    if (!is_local && goodbye[0]) od_disp(goodbye, (INT)strlen(goodbye), FALSE);
    goodbye[0] = 0;
}

/* file: DOOR32.SYS (a bare name in the current folder: OpenDoors keeps only 60
 * characters of the path). local: OpenDoors' own window on this machine. */
void gh_od_start(const char *file, int local, int window, const char *bye)
{
    is_local = local;
    strncpy(goodbye, bye, sizeof goodbye - 1);
    strcpy(od_control.od_prog_name, "Gray Haven");
    strcpy(od_control.od_prog_version, "Gray Haven 1.1");
    strcpy(od_control.od_prog_copyright, "OpenDoors 6.30 inside");
    od_control.od_nocopyright = TRUE;
    od_control.od_cmd_show = getenv("GRAYHAVEN_BACKGROUND") ? SW_SHOWNOACTIVATE : SW_SHOWNORMAL;
    od_control.od_in_buf_size = 4096;
    od_control.od_inactivity = 300;
    od_control.od_inactive_warning = 30;
    od_control.od_time_msg_func = on_time_message;
    od_control.od_before_exit = on_exit_door;
    od_control.od_clear_on_exit = FALSE;
    od_control.od_no_ra_codes = TRUE;
    od_control.od_silent_mode = !window;
    if (local) {
        od_control.od_force_local = TRUE;
        od_control.od_disable |= DIS_NAME_PROMPT;
    }
    if (file && file[0]) strncpy(od_control.info_path, file, sizeof od_control.info_path - 1);
    od_init();
    if (od_control.baud == 0) is_local = 1;   /* DOOR32.SYS said "local" */
}

int gh_od_is_local(void) { return is_local; }
int gh_od_carrier(void) { return is_local || od_carrier(); }
int gh_od_minutes(void) { return od_control.user_timelimit; }
int gh_od_node(void) { return od_control.od_node; }

void gh_od_name(char *out, int size)
{
    const char *n = od_control.user_handle[0] ? od_control.user_handle : od_control.user_name;
    strncpy(out, n, size - 1);
    out[size - 1] = 0;
}

void gh_od_send(const char *bytes, int n) { if (n > 0 && !is_local) od_disp(bytes, n, FALSE); }
void gh_od_mirror(const char *text) { od_disp_emu(text, FALSE); }

/* 0: nothing within wait_ms. 1: a character. 2: a special key from this machine's keyboard. */
int gh_od_key(int wait_ms, unsigned char *key)
{
    tODInputEvent e;
    memset(&e, 0, sizeof e);
    if (!od_get_input(&e, (tODMilliSec)wait_ms, GETIN_RAW)) return 0;
    *key = (unsigned char)e.chKeyPress;
    return e.EventType == EVENT_EXTENDED_KEY ? 2 : 1;
}

int gh_od_message(char *out, int size)
{
    if (InterlockedCompareExchange(&message_ready, 0, 0) == 0) return 0;
    strncpy(out, message, size - 1);
    out[size - 1] = 0;
    InterlockedExchange(&message_ready, 0);
    return 1;
}

void gh_od_exit(int code) { od_exit(code, FALSE); }
