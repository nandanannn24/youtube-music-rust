#import <Foundation/Foundation.h>

extern void ytm_ios_main(void);
extern void aeri_ios_on_insets_changed(float top, float bottom, float left, float right, float ime_bottom);
extern void aeri_ios_on_back_swipe(void);
extern void aeri_ios_on_auth_result(int64_t req_id, int32_t ok, const char * _Nullable payload);
extern void aeri_ios_on_media_action(const char * _Nonnull action, int64_t pos_ms);
