// The run-time type information of hipRAND's `enum hiprandStatus` (`_ZTI13hiprandStatus`, `_ZTS13hiprandStatus`),
// which libhiprand.so.1 exports because hipRAND's amd_detail/hiprand.cpp throws the enum's values (its conversions
// to rocRAND's types throw `HIPRAND_STATUS_TYPE_ERROR`, caught in the calling function). zlocm's conversions return
// the status instead; the type information is that of the same enum, as the C++ compiler emits it.

enum hiprandStatus
{
    HIPRAND_STATUS_SUCCESS = 0
};

#include <typeinfo>

// Referring to the type information makes the compiler emit it (as a weak definition the export list keeps).
extern "C" const std::type_info& zlocm_hiprand_status_type_info()
{
    return typeid(hiprandStatus);
}
