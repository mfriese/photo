#include "photosuite.h"
#import <Foundation/Foundation.h>
#import <SystemConfiguration/SystemConfiguration.h>
#include <ifaddrs.h>
#include <net/if.h>
#include <netinet/in.h>
#include <stdlib.h>
#include <string.h>

// Resolve an active Wi-Fi IPv4 interface without requesting SSID/location data.
int photosuite_wifi_ipv4(uint32_t *address, uint32_t *mask, uint32_t *index) {
    @autoreleasepool {
        struct ifaddrs *interfaces = NULL;
        if (getifaddrs(&interfaces) != 0) return 1;
        CFArrayRef networks = SCNetworkInterfaceCopyAll();
        int result = 1;
        if (networks) {
            for (CFIndex i = 0; i < CFArrayGetCount(networks) && result; ++i) {
                SCNetworkInterfaceRef network = (SCNetworkInterfaceRef)CFArrayGetValueAtIndex(networks, i);
                CFStringRef type = SCNetworkInterfaceGetInterfaceType(network);
                CFStringRef name = SCNetworkInterfaceGetBSDName(network);
                if (!type || !name || !CFEqual(type, kSCNetworkInterfaceTypeIEEE80211)) continue;
                char bsd[IF_NAMESIZE];
                if (!CFStringGetCString(name, bsd, sizeof(bsd), kCFStringEncodingUTF8)) continue;
                for (struct ifaddrs *ifa = interfaces; ifa; ifa = ifa->ifa_next) {
                    if (!ifa->ifa_addr || !ifa->ifa_netmask || ifa->ifa_addr->sa_family != AF_INET ||
                        ifa->ifa_netmask->sa_family != AF_INET || strcmp(ifa->ifa_name, bsd) ||
                        (ifa->ifa_flags & (IFF_UP | IFF_RUNNING)) != (IFF_UP | IFF_RUNNING)) continue;
                    uint32_t ip = ntohl(((struct sockaddr_in *)ifa->ifa_addr)->sin_addr.s_addr);
                    uint32_t bits = ntohl(((struct sockaddr_in *)ifa->ifa_netmask)->sin_addr.s_addr);
                    BOOL local = (ip >> 24) == 10 || (ip >> 20) == 0xAC1 ||
                        (ip >> 16) == 0xC0A8 || (ip >> 16) == 0xA9FE;
                    if (!local || !bits || !if_nametoindex(bsd)) continue;
                    *address = ip;
                    *mask = bits;
                    *index = if_nametoindex(bsd);
                    result = 0;
                    break;
                }
            }
            CFRelease(networks);
        }
        freeifaddrs(interfaces);
        return result;
    }
}
