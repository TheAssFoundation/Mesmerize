// gamemode-client SECONDS : a game that asks for GameMode itself, as the ones from Feral do, through the client library. Prints each answer.
// Built for 64 and for 32 bits. Also as somebody who registers another process (argument 2, its number).
#include "gamemode_client.h"
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
int main(int n, char **a) {
  printf("start %d", gamemode_request_start()); printf(" status %d", gamemode_query_status());
  if (n > 2) { int other = atoi(a[2]); printf(" other %d", gamemode_request_start_for(other)); printf(" status %d", gamemode_query_status_for(other)); printf(" end %d", gamemode_request_end_for(other)); }
  fflush(stdout); sleep(atoi(a[1])); printf(" end %d", gamemode_request_end()); printf(" status %d\n", gamemode_query_status());
  return 0;
}
