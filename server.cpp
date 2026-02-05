#include <stdio.h>      
#include <stdlib.h>     
#include <string.h>     
#include <sys/types.h>  
#include <sys/socket.h> 
#include <netinet/in.h> 
#include <arpa/inet.h>  
#include <unistd.h>     



int main (int argc, char *argv[]) {
	int listener = socket(AF_INET, SOCK_STREAM, 0);
	sockaddr_in serveradd;
	serveradd.sin_family = AF_INET;
	serveradd.sin_addr.s_addr = INADDR_ANY;
	serveradd.sin_port = htons(9090);
	if (bind(listener, (struct sockaddr*)&serveradd, sizeof(serveradd)) < 0) {
	    perror("bind failed");
	    return 1;
	}

	if (listen(listener, 5) < 0) {
		perror("listen failed");
		return 1;
	}

	printf("Server is listening on port 9090\n");

	int client = accept(listener, NULL, NULL);
	if (client >= 0) {
		printf("Client connected!\n");
		const char *message = "Hello, client!\n";
		int bytes_sent = send(client, message, strlen(message), 0);
		if (bytes_sent < 0) {
			perror("send failed");
		}
		close(client);
	}
	close(listener);
}
